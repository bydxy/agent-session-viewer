//! Debounced filesystem watcher, byte-offset tailing, and bounded event bus.

use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc as std_mpsc, Arc, Condvar, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::{mpsc, Notify};

use crate::discovery::{discover_sources, DiscoveredArtifact, SourceArtifactKind};
use crate::error::CoreError;
use crate::index::{IndexStore, IndexedFileState};
use crate::model::{
    ArchiveUpdateBatch, CompatibilityStatus, SessionStatus, SessionSummary, SubagentLink,
};
use crate::parser::{
    compute_file_prefix_digest, parse_rollout_incremental_chunked_confined,
    read_session_index_hints_confined, ParsedRolloutBatch, PrefixDigest, SessionIndexHint,
    CODEX_PARSER_VERSION,
};
use crate::redact::Redactor;

const WATCHER_CHUNK_SIZE: usize = 2_000;
const PROGRESS_FLUSH_INTERVAL: Duration = Duration::from_millis(250);
const PROGRESS_FLUSH_FILES: usize = 6;
const SHUTDOWN_SENTINEL: &str = "__asv_sync_cancelled__";

type WriterJob = Box<dyn FnOnce(&mut IndexStore) + Send + 'static>;

enum WriterCommand {
    Execute(WriterJob),
    Shutdown,
}

struct DbWriteActorInner {
    tx: Mutex<Option<std_mpsc::Sender<WriterCommand>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for DbWriteActorInner {
    fn drop(&mut self) {
        if let Ok(mut tx_slot) = self.tx.lock() {
            if let Some(tx) = tx_slot.take() {
                let _ = tx.send(WriterCommand::Shutdown);
            }
        }
        let handle = self.worker.lock().ok().and_then(|mut worker| worker.take());
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

/// Exclusive single-thread writer actor for SQLite index mutations.
/// No caller holds a mutex while performing filesystem or SQLite I/O.
#[derive(Clone)]
pub struct DbWriteActor {
    inner: Arc<DbWriteActorInner>,
}

impl DbWriteActor {
    /// Spawn a dedicated writer OS thread owning its WAL SQLite connection.
    pub fn open(db_path: PathBuf, parser_version: String) -> Result<Self, CoreError> {
        let (tx, rx) = std_mpsc::channel::<WriterCommand>();
        let (ready_tx, ready_rx) = std_mpsc::sync_channel::<Result<(), CoreError>>(1);
        let worker = thread::Builder::new()
            .name("asv-sqlite-writer".to_owned())
            .spawn(move || {
                let mut store = match IndexStore::open(&db_path, &parser_version) {
                    Ok(store) => {
                        let _ = ready_tx.send(Ok(()));
                        store
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                        return;
                    }
                };
                while let Ok(command) = rx.recv() {
                    match command {
                        WriterCommand::Execute(job) => job(&mut store),
                        WriterCommand::Shutdown => break,
                    }
                }
            })
            .map_err(|error| {
                CoreError::database(format!("spawn sqlite writer thread failed: {error}"))
            })?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                inner: Arc::new(DbWriteActorInner {
                    tx: Mutex::new(Some(tx)),
                    worker: Mutex::new(Some(worker)),
                }),
            }),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(error) => {
                let _ = worker.join();
                Err(CoreError::database(format!(
                    "sqlite writer initialization channel failed: {error}"
                )))
            }
        }
    }

    /// Execute one closure exclusively on the writer thread without holding a mutex across I/O.
    pub fn run<T, F>(&self, job: F) -> Result<T, CoreError>
    where
        T: Send + 'static,
        F: FnOnce(&mut IndexStore) -> Result<T, CoreError> + Send + 'static,
    {
        let (reply_tx, reply_rx) = std_mpsc::sync_channel::<Result<T, CoreError>>(1);
        {
            // Keep tx_slot locked only for non-blocking enqueue so Shutdown cannot overtake accepted work.
            let tx_slot = self
                .inner
                .tx
                .lock()
                .map_err(|_| CoreError::database("sqlite writer channel lock poisoned"))?;
            let Some(sender) = tx_slot.as_ref() else {
                return Err(CoreError::database("sqlite writer has already shut down"));
            };
            sender
                .send(WriterCommand::Execute(Box::new(move |store| {
                    let _ = reply_tx.send(job(store));
                })))
                .map_err(|_| CoreError::database("sqlite writer thread exited"))?;
        }
        reply_rx
            .recv()
            .map_err(|_| CoreError::database("sqlite writer did not return a result"))?
    }

    /// Shut down the writer thread cleanly and wait for queued writes to exit.
    pub fn shutdown(&self) {
        if let Ok(mut tx_slot) = self.inner.tx.lock() {
            if let Some(tx) = tx_slot.take() {
                let _ = tx.send(WriterCommand::Shutdown);
            }
        }
        let handle = self
            .inner
            .worker
            .lock()
            .ok()
            .and_then(|mut worker| worker.take());
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

/// Perform one read-only synchronization pass over a Codex home.
pub fn sync_codex_home_once(
    codex_home: &Path,
    store: &mut IndexStore,
) -> Result<ArchiveUpdateBatch, CoreError> {
    let shutdown = ShutdownToken::new();
    sync_codex_home_streaming(codex_home, store, &shutdown, |_| {})
}

struct SyncProgress<'a, F> {
    on_batch: &'a mut F,
    last_emit: Instant,
    emitted_batches: u64,
    files_since_emit: usize,
    pending_added: u64,
    pending_updated: Vec<String>,
    pending_events: u64,
    pending_errors: u64,
    total_added: u64,
    total_updated: Vec<String>,
    total_events: u64,
    total_errors: u64,
}

impl<'a, F> SyncProgress<'a, F>
where
    F: FnMut(ArchiveUpdateBatch),
{
    fn new(on_batch: &'a mut F) -> Self {
        Self {
            on_batch,
            last_emit: Instant::now(),
            emitted_batches: 0,
            files_since_emit: 0,
            pending_added: 0,
            pending_updated: Vec::new(),
            pending_events: 0,
            pending_errors: 0,
            total_added: 0,
            total_updated: Vec::new(),
            total_events: 0,
            total_errors: 0,
        }
    }

    fn record_chunk(&mut self, added: u64, session_id: &str, events: u64, errors: u64) {
        self.pending_added += added;
        self.total_added += added;
        self.pending_events += events;
        self.total_events += events;
        self.pending_errors += errors;
        self.total_errors += errors;
        if !self.pending_updated.iter().any(|id| id == session_id) {
            self.pending_updated.push(session_id.to_owned());
        }
        if !self.total_updated.iter().any(|id| id == session_id) {
            self.total_updated.push(session_id.to_owned());
        }
    }

    fn maybe_flush_intermediate(&mut self) {
        if self.pending_events == 0 && self.pending_added == 0 && self.pending_updated.is_empty() {
            return;
        }
        if self.emitted_batches == 0
            || self.last_emit.elapsed() >= PROGRESS_FLUSH_INTERVAL
            || self.files_since_emit >= PROGRESS_FLUSH_FILES
        {
            self.emit_pending(true);
        }
    }

    fn emit_pending(&mut self, indexing_in_progress: bool) {
        let batch = ArchiveUpdateBatch {
            added_sessions: std::mem::take(&mut self.pending_added),
            updated_session_ids: std::mem::take(&mut self.pending_updated),
            new_events: std::mem::take(&mut self.pending_events),
            parse_errors: std::mem::take(&mut self.pending_errors),
            indexing_in_progress,
        };
        self.last_emit = Instant::now();
        self.files_since_emit = 0;
        self.emitted_batches += 1;
        (self.on_batch)(batch);
    }

    fn finish_summary(self) -> ArchiveUpdateBatch {
        ArchiveUpdateBatch {
            added_sessions: self.total_added,
            updated_session_ids: self.total_updated,
            new_events: self.total_events,
            parse_errors: self.total_errors,
            indexing_in_progress: false,
        }
    }
}

/// Synchronize a Codex home newest-first in bounded chunks, emitting incremental progress
/// batches and cancelling cleanly if `shutdown` is signalled.
pub fn sync_codex_home_streaming<F>(
    codex_home: &Path,
    store: &mut IndexStore,
    shutdown: &ShutdownToken,
    on_batch: F,
) -> Result<ArchiveUpdateBatch, CoreError>
where
    F: FnMut(ArchiveUpdateBatch),
{
    sync_codex_home_streaming_with_writer(codex_home, store, shutdown, None, on_batch)
}

/// Synchronize a Codex home with an optional dedicated SQLite writer actor.
pub fn sync_codex_home_streaming_with_writer<F>(
    codex_home: &Path,
    store: &mut IndexStore,
    shutdown: &ShutdownToken,
    writer: Option<&Arc<DbWriteActor>>,
    mut on_batch: F,
) -> Result<ArchiveUpdateBatch, CoreError>
where
    F: FnMut(ArchiveUpdateBatch),
{
    let mut report = discover_sources(codex_home)?;
    if let Some(critical) = report.warnings.iter().find(|warning| {
        warning.contains("rollout directory skipped")
            || warning.contains("could not inspect directory")
    }) {
        return Err(CoreError::io(
            "scan codex archive",
            codex_home,
            std::io::Error::other(critical.clone()),
        ));
    }
    let canonical_home = std::fs::canonicalize(codex_home)
        .map_err(|error| CoreError::io("canonicalize codex archive", codex_home, error))?;
    // Process newest rollout files first so recent sessions appear in the UI immediately.
    report.rollouts.sort_by(|left, right| {
        right
            .mtime_ns
            .cmp(&left.mtime_ns)
            .then_with(|| right.relative_path.cmp(&left.relative_path))
    });
    let hints = report
        .session_index
        .as_ref()
        .map(|artifact| read_session_index_hints_confined(&artifact.path, Some(&canonical_home)))
        .transpose()?
        .unwrap_or_default();
    let redactor = Redactor::shared()?;
    let total_rollouts = report.rollouts.len();
    let mut progress = SyncProgress::new(&mut on_batch);

    for (file_idx, artifact) in report.rollouts.into_iter().enumerate() {
        if shutdown.is_cancelled() {
            break;
        }
        let stable_key = stable_file_key(&artifact.relative_path);
        let prev_with_sig = store
            .get_file_state_with_sig(&artifact.file_key)?
            .or(store.get_file_state_with_sig(&stable_key)?);
        let previous = prev_with_sig.as_ref().map(|(state, _)| state.clone());
        let prev_head_sig = prev_with_sig
            .as_ref()
            .map(|(_, sig)| sig.clone())
            .unwrap_or_default();
        let compressed = artifact.kind == SourceArtifactKind::RolloutZstd;
        let verified_digest = verify_prefix_digest(
            &artifact.path,
            &canonical_home,
            compressed,
            artifact.size_bytes,
            previous.as_ref(),
            &prev_head_sig,
        );
        let identity_matches = verified_digest.is_some();
        if identity_matches {
            if let Some(state) = previous.as_ref() {
                let offset_complete = compressed || state.byte_offset >= artifact.size_bytes;
                if state.size_bytes == artifact.size_bytes
                    && state.mtime_ns == artifact.mtime_ns as u64
                    && offset_complete
                    && state.parser_version == CODEX_PARSER_VERSION
                {
                    continue;
                }
            }
        }

        let old_summary = if identity_matches {
            previous
                .as_ref()
                .map(|_| store.get_session_summary_by_source(&artifact.relative_path))
                .transpose()?
                .flatten()
                .map(|(summary, _)| summary)
        } else {
            None
        };
        let mut subagents = if identity_matches && previous.is_some() {
            store.get_session_owner_subagents(&artifact.relative_path)?
        } else {
            Vec::new()
        };
        let mut is_first_chunk = true;
        let has_later_files = file_idx + 1 < total_rollouts;

        let stream_res = stream_artifact(
            &artifact,
            &canonical_home,
            previous.as_ref(),
            old_summary.as_ref(),
            verified_digest,
            identity_matches,
            WATCHER_CHUNK_SIZE,
            |parsed, replacing| {
                if shutdown.is_cancelled() {
                    return Err(CoreError::invalid_argument(SHUTDOWN_SENTINEL));
                }
                let mut summary = merge_summary(
                    old_summary.as_ref(),
                    &parsed.summary,
                    parsed.summary.event_count,
                    replacing,
                );
                apply_hint(&mut summary, hints.get(&parsed.session_id));
                let redacted_summary = redactor.redact_summary(&summary).0;
                let summary_id = redacted_summary.id.clone();
                let redacted_events = parsed
                    .events
                    .iter()
                    .map(|event| redactor.redact_event(event).0)
                    .collect::<Vec<_>>();
                let chunk_parse_errors = redacted_events
                    .iter()
                    .filter(|event| event.compatibility == CompatibilityStatus::ParseError)
                    .count() as u64;
                let fts_terms = redacted_events
                    .iter()
                    .map(|event| (event.id.clone(), event.summary.clone()))
                    .collect::<Vec<_>>();
                if replacing && is_first_chunk {
                    subagents.clear();
                }
                merge_subagents(&mut subagents, parsed.subagents);
                let state = IndexedFileState {
                    file_key: stable_key.clone(),
                    relative_path: artifact.relative_path.clone(),
                    size_bytes: artifact.size_bytes,
                    mtime_ns: artifact.mtime_ns.min(u64::MAX as u128) as u64,
                    byte_offset: parsed.next_byte_offset,
                    last_line: parsed.next_line_number,
                    parser_version: CODEX_PARSER_VERSION.to_owned(),
                    status: if parsed.pending_partial.is_some() {
                        "pending_partial"
                    } else {
                        "indexed"
                    }
                    .to_owned(),
                };
                let stored_head_sig = parsed.prefix_digest.map(PrefixDigest::encode);
                let replace_flag = replacing && is_first_chunk;
                let added = u64::from(old_summary.is_none() && is_first_chunk);
                let chunk_len = redacted_events.len() as u64;

                if let Some(actor) = writer {
                    let commit_shutdown = shutdown.clone();
                    let subagents_commit = subagents.clone();
                    actor.run(move |write_store| {
                        if commit_shutdown.is_cancelled() {
                            return Err(CoreError::invalid_argument(SHUTDOWN_SENTINEL));
                        }
                        write_store.upsert_file_batch_with_head_sig(
                            &state,
                            &redacted_summary,
                            &redacted_events,
                            &subagents_commit,
                            &fts_terms,
                            Some(replace_flag),
                            stored_head_sig.as_deref(),
                        )
                    })?;
                } else {
                    if shutdown.is_cancelled() {
                        return Err(CoreError::invalid_argument(SHUTDOWN_SENTINEL));
                    }
                    store.upsert_file_batch_with_head_sig(
                        &state,
                        &redacted_summary,
                        &redacted_events,
                        &subagents,
                        &fts_terms,
                        Some(replace_flag),
                        stored_head_sig.as_deref(),
                    )?;
                }

                progress.record_chunk(added, &summary_id, chunk_len, chunk_parse_errors);
                if has_later_files && !is_first_chunk {
                    progress.maybe_flush_intermediate();
                }
                is_first_chunk = false;
                Ok(())
            },
        );

        match stream_res {
            Ok(()) => {}
            Err(CoreError::InvalidArgument { message: reason }) if reason == SHUTDOWN_SENTINEL => {
                break
            }
            Err(error) => return Err(error),
        }

        progress.files_since_emit += 1;
        if has_later_files {
            progress.maybe_flush_intermediate();
        }
    }

    progress.emit_pending(false);
    Ok(progress.finish_summary())
}

#[allow(clippy::too_many_arguments)]
fn stream_artifact<F>(
    artifact: &DiscoveredArtifact,
    canonical_home: &Path,
    previous: Option<&IndexedFileState>,
    old_summary: Option<&SessionSummary>,
    verified_digest: Option<PrefixDigest>,
    identity_matches: bool,
    chunk_size: usize,
    mut on_chunk: F,
) -> Result<(), CoreError>
where
    F: FnMut(ParsedRolloutBatch, bool) -> Result<(), CoreError>,
{
    let is_jsonl = artifact.kind == SourceArtifactKind::RolloutJsonl;
    let can_append = is_jsonl
        && identity_matches
        && previous.is_some_and(|state| {
            state.parser_version == CODEX_PARSER_VERSION && artifact.size_bytes >= state.byte_offset
        });
    if can_append {
        let state = previous.ok_or_else(|| CoreError::invalid_argument("missing rollout state"))?;
        let initial_id = old_summary.map(|summary| summary.id.as_str());
        let event_count = old_summary.map_or(0, |summary| summary.event_count);
        return parse_rollout_incremental_chunked_confined(
            &artifact.path,
            Some(canonical_home),
            verified_digest,
            &artifact.relative_path,
            initial_id,
            state.byte_offset,
            state.last_line,
            event_count,
            false,
            chunk_size,
            |chunk| on_chunk(chunk, false),
        );
    }
    parse_rollout_incremental_chunked_confined(
        &artifact.path,
        Some(canonical_home),
        None,
        &artifact.relative_path,
        None,
        0,
        0,
        0,
        !is_jsonl,
        chunk_size,
        |chunk| on_chunk(chunk, true),
    )
}

fn merge_summary(
    existing: Option<&SessionSummary>,
    parsed: &SessionSummary,
    parsed_count: u64,
    replacing: bool,
) -> SessionSummary {
    if existing.is_none() || replacing {
        return parsed.clone();
    }
    let previous = match existing {
        Some(value) => value,
        None => return parsed.clone(),
    };
    SessionSummary {
        id: previous.id.clone(),
        title: if parsed.title.is_empty() || parsed.title == parsed.id {
            previous.title.clone()
        } else {
            parsed.title.clone()
        },
        cwd_display: choose_string(&parsed.cwd_display, &previous.cwd_display),
        model: parsed.model.clone().or_else(|| previous.model.clone()),
        status: choose_status(parsed.status, previous.status),
        started_at: parsed
            .started_at
            .clone()
            .or_else(|| previous.started_at.clone()),
        updated_at: latest_timestamp(previous.updated_at.as_ref(), parsed.updated_at.as_ref()),
        event_count: previous.event_count.saturating_add(parsed_count),
        tool_calls: previous.tool_calls.saturating_add(parsed.tool_calls),
        errors: previous.errors.saturating_add(parsed.errors),
        token_total: add_optional(previous.token_total, parsed.token_total),
        token_input: add_optional(previous.token_input, parsed.token_input),
        token_output: add_optional(previous.token_output, parsed.token_output),
        source_file: previous.source_file.clone(),
        compatibility: combine_compatibility(previous.compatibility, parsed.compatibility),
    }
}

fn choose_string(parsed: &str, previous: &str) -> String {
    if parsed.is_empty() {
        previous.to_owned()
    } else {
        parsed.to_owned()
    }
}
fn choose_status(parsed: SessionStatus, previous: SessionStatus) -> SessionStatus {
    if parsed == SessionStatus::Unknown {
        previous
    } else {
        parsed
    }
}
fn latest_timestamp(previous: Option<&String>, parsed: Option<&String>) -> Option<String> {
    match (previous, parsed) {
        (Some(left), Some(right)) => Some(left.max(right).to_owned()),
        (Some(value), None) | (None, Some(value)) => Some(value.clone()),
        (None, None) => None,
    }
}
fn add_optional(previous: Option<u64>, parsed: Option<u64>) -> Option<u64> {
    match (previous, parsed) {
        (Some(left), Some(right)) => Some(left.saturating_add(right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}
fn apply_hint(summary: &mut SessionSummary, hint: Option<&SessionIndexHint>) {
    let Some(hint) = hint else { return };
    if (summary.title.is_empty() || summary.title == summary.id)
        && hint.title.as_ref().is_some_and(|title| !title.is_empty())
    {
        summary.title = hint.title.clone().unwrap_or_default();
    }
    if summary.cwd_display.is_empty() {
        summary.cwd_display = hint.cwd.clone().unwrap_or_default();
    }
    if summary.started_at.is_none() {
        summary.started_at = hint.created_at.clone();
    }
    if summary.updated_at.is_none() {
        summary.updated_at = hint.updated_at.clone();
    }
}
fn merge_subagents(target: &mut Vec<SubagentLink>, additions: Vec<SubagentLink>) {
    for link in additions {
        if let Some(existing) = target.iter_mut().find(|item| {
            item.session_id == link.session_id
                && item.parent_session_id == link.parent_session_id
                && item.spawn_event_id == link.spawn_event_id
        }) {
            *existing = link;
        } else {
            target.push(link);
        }
    }
}
fn combine_compatibility(
    left: CompatibilityStatus,
    right: CompatibilityStatus,
) -> CompatibilityStatus {
    use CompatibilityStatus::*;
    match (left, right) {
        (ParseError, _) | (_, ParseError) => ParseError,
        (Unknown, _) | (_, Unknown) => Unknown,
        (Partial, _) | (_, Partial) => Partial,
        (Unsupported, _) | (_, Unsupported) => Unsupported,
        _ => Supported,
    }
}
fn stable_file_key(relative_path: &str) -> String {
    format!("path:{relative_path}")
}

fn verify_prefix_digest(
    path: &Path,
    canonical_home: &Path,
    compressed: bool,
    actual_size: u64,
    previous: Option<&IndexedFileState>,
    prev_head_sig: &str,
) -> Option<PrefixDigest> {
    let Some(state) = previous else {
        return Some(PrefixDigest::new(compressed));
    };
    if compressed && actual_size == 0 {
        return Some(PrefixDigest::new(true));
    }
    if !compressed && state.byte_offset == 0 {
        return Some(PrefixDigest::new(false));
    }
    let expected = PrefixDigest::decode(prev_head_sig)?;
    if expected.compressed != compressed {
        return None;
    }
    let expected_limit = if compressed {
        actual_size
    } else {
        if actual_size < expected.bytes_hashed || expected.bytes_hashed != state.byte_offset {
            return None;
        }
        expected.bytes_hashed
    };
    if expected.bytes_hashed != expected_limit {
        return None;
    }
    let actual =
        compute_file_prefix_digest(path, Some(canonical_home), compressed, expected_limit)?;
    if actual == expected {
        Some(actual)
    } else {
        None
    }
}

fn is_archive_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name == "session_index.jsonl"
                || name.ends_with(".jsonl")
                || name.ends_with(".jsonl.zst")
        })
}

/// Configuration for the debounced archive watcher.
#[derive(Debug, Clone)]
pub struct WatcherConfig {
    pub debounce: Duration,
    pub channel_capacity: usize,
    pub poll_fallback: Duration,
}
impl Default for WatcherConfig {
    fn default() -> Self {
        Self {
            debounce: Duration::from_millis(75),
            channel_capacity: 64,
            poll_fallback: Duration::from_secs(2),
        }
    }
}

/// A lock-free cancellation primitive backed by an atomic flag, Tokio `Notify`,
/// and a worker-thread `Condvar` signal.
#[derive(Clone)]
pub struct ShutdownToken {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
    signal: Arc<(Mutex<bool>, Condvar)>,
}
impl Default for ShutdownToken {
    fn default() -> Self {
        Self::new()
    }
}

impl ShutdownToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(Notify::new()),
            signal: Arc::new((Mutex::new(false), Condvar::new())),
        }
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.notify.notify_waiters();
        if let Ok(mut stopped) = self.signal.0.lock() {
            *stopped = true;
            self.signal.1.notify_all();
        }
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    pub async fn cancelled(&self) {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

#[derive(Default)]
struct WatcherSignals {
    state: Mutex<WatcherSignalState>,
    cvar: Condvar,
}

#[derive(Default)]
struct WatcherSignalState {
    dirty: bool,
    closed: bool,
}

impl WatcherSignals {
    fn mark_dirty(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.dirty = true;
            self.cvar.notify_all();
        }
    }

    fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            self.cvar.notify_all();
        }
    }

    fn wait_poll_or_dirty(&self, timeout: Duration, shutdown: &ShutdownToken) -> Option<bool> {
        let Ok(mut state) = self.state.lock() else {
            return None;
        };
        if shutdown.is_cancelled() || state.closed {
            return None;
        }
        if state.dirty {
            state.dirty = false;
            return Some(true);
        }
        let (mut next, _) = self.cvar.wait_timeout(state, timeout).ok()?;
        if shutdown.is_cancelled() || next.closed {
            return None;
        }
        let dirty = std::mem::take(&mut next.dirty);
        Some(dirty)
    }

    fn debounce(&self, delay: Duration, shutdown: &ShutdownToken) -> bool {
        let deadline = Instant::now() + delay;
        loop {
            if shutdown.is_cancelled() {
                return false;
            }
            let now = Instant::now();
            if now >= deadline {
                return !shutdown.is_cancelled();
            }
            let remaining = deadline - now;
            let Ok(state) = self.state.lock() else {
                return false;
            };
            if state.closed || shutdown.is_cancelled() {
                return false;
            }
            let (mut next, _) = match self.cvar.wait_timeout(state, remaining) {
                Ok(pair) => pair,
                Err(_) => return false,
            };
            if next.closed || shutdown.is_cancelled() {
                return false;
            }
            next.dirty = false;
        }
    }
}

/// A running archive synchronization task and its bounded update stream.
pub struct ArchiveWatcher {
    shutdown: ShutdownToken,
    signals: Arc<WatcherSignals>,
    worker: Option<JoinHandle<()>>,
}

impl ArchiveWatcher {
    pub async fn start(
        codex_home: PathBuf,
        db_path: PathBuf,
        config: WatcherConfig,
    ) -> Result<(Self, mpsc::Receiver<ArchiveUpdateBatch>), CoreError> {
        Self::start_with_writer(codex_home, db_path, config, None).await
    }

    pub async fn start_with_writer(
        codex_home: PathBuf,
        db_path: PathBuf,
        config: WatcherConfig,
        writer: Option<Arc<DbWriteActor>>,
    ) -> Result<(Self, mpsc::Receiver<ArchiveUpdateBatch>), CoreError> {
        if config.channel_capacity == 0 {
            return Err(CoreError::invalid_argument(
                "watcher channel capacity must be positive",
            ));
        }
        if config.debounce.is_zero() || config.poll_fallback.is_zero() {
            return Err(CoreError::invalid_argument(
                "watcher timing values must be positive",
            ));
        }
        let (updates_tx, updates_rx) = mpsc::channel(config.channel_capacity);
        let signals = Arc::new(WatcherSignals::default());
        let callback_signals = Arc::clone(&signals);
        let mut filesystem_watcher =
            notify::recommended_watcher(move |result: Result<Event, notify::Error>| {
                if result.is_ok_and(|event| event.paths.iter().any(|path| is_archive_path(path))) {
                    callback_signals.mark_dirty();
                }
            })
            .map_err(|error| {
                CoreError::database(format!("create archive watcher failed: {error}"))
            })?;
        filesystem_watcher
            .watch(&codex_home, RecursiveMode::Recursive)
            .map_err(|error| CoreError::database(format!("watch archive failed: {error}")))?;

        let shutdown = ShutdownToken::new();
        let worker_shutdown = shutdown.clone();
        let worker_signals = Arc::clone(&signals);
        let worker = thread::Builder::new()
            .name("asv-archive-watcher".to_owned())
            .spawn(move || {
                run_watcher_worker(
                    codex_home,
                    db_path,
                    config,
                    filesystem_watcher,
                    worker_signals,
                    updates_tx,
                    worker_shutdown,
                    writer,
                );
            })
            .map_err(|error| {
                CoreError::database(format!("spawn archive watcher thread failed: {error}"))
            })?;

        Ok((
            Self {
                shutdown,
                signals,
                worker: Some(worker),
            },
            updates_rx,
        ))
    }

    pub fn trigger_rescan(&self) -> Result<(), CoreError> {
        if self.shutdown.is_cancelled() {
            return Err(CoreError::database(
                "trigger archive rescan failed: watcher already shut down",
            ));
        }
        self.signals.mark_dirty();
        Ok(())
    }

    pub async fn shutdown(mut self) -> Result<(), CoreError> {
        self.shutdown.cancel();
        self.signals.close();
        if let Some(worker) = self.worker.take() {
            tokio::task::spawn_blocking(move || worker.join())
                .await
                .map_err(|error| {
                    CoreError::database(format!("join archive watcher task failed: {error}"))
                })?
                .map_err(|_| CoreError::database("archive watcher thread panicked"))?;
        }
        Ok(())
    }

    pub fn shutdown_blocking(mut self) -> Result<(), CoreError> {
        self.shutdown.cancel();
        self.signals.close();
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| CoreError::database("archive watcher thread panicked"))?;
        }
        Ok(())
    }
}

impl Drop for ArchiveWatcher {
    fn drop(&mut self) {
        self.shutdown.cancel();
        self.signals.close();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn send_batch_cancellable(
    tx: &mpsc::Sender<ArchiveUpdateBatch>,
    batch: ArchiveUpdateBatch,
    shutdown: &ShutdownToken,
) {
    let mut pending = batch;
    loop {
        match tx.try_send(pending) {
            Ok(()) => return,
            Err(mpsc::error::TrySendError::Full(returned)) => {
                if shutdown.is_cancelled() {
                    return;
                }
                pending = returned;
                thread::sleep(Duration::from_millis(5));
            }
            Err(mpsc::error::TrySendError::Closed(_)) => return,
        }
    }
}

fn idle_batch() -> ArchiveUpdateBatch {
    ArchiveUpdateBatch {
        added_sessions: 0,
        updated_session_ids: Vec::new(),
        new_events: 0,
        parse_errors: 0,
        indexing_in_progress: false,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_watcher_worker(
    codex_home: PathBuf,
    db_path: PathBuf,
    config: WatcherConfig,
    filesystem_watcher: RecommendedWatcher,
    signals: Arc<WatcherSignals>,
    updates_tx: mpsc::Sender<ArchiveUpdateBatch>,
    shutdown: ShutdownToken,
    writer: Option<Arc<DbWriteActor>>,
) {
    let _fs_watch_guard = filesystem_watcher;
    let mut store = match if writer.is_some() {
        IndexStore::open_read_only(&db_path, CODEX_PARSER_VERSION)
    } else {
        IndexStore::open(&db_path, CODEX_PARSER_VERSION)
    } {
        Ok(store) => store,
        Err(error) => {
            tracing::warn!("open archive store failed: {error}");
            if !shutdown.is_cancelled() {
                send_batch_cancellable(&updates_tx, idle_batch(), &shutdown);
            }
            return;
        }
    };

    let mut sent_idle = false;
    let initial_result = sync_codex_home_streaming_with_writer(
        &codex_home,
        &mut store,
        &shutdown,
        writer.as_ref(),
        |batch| {
            if !batch.indexing_in_progress {
                sent_idle = true;
            }
            send_batch_cancellable(&updates_tx, batch, &shutdown);
        },
    );

    if let Err(error) = initial_result {
        tracing::warn!("initial background sync failed: {error}");
        if !shutdown.is_cancelled() {
            send_batch_cancellable(&updates_tx, idle_batch(), &shutdown);
        }
        return;
    }

    if !sent_idle && !shutdown.is_cancelled() {
        send_batch_cancellable(&updates_tx, idle_batch(), &shutdown);
    }

    while let Some(dirty) = signals.wait_poll_or_dirty(config.poll_fallback, &shutdown) {
        if shutdown.is_cancelled() {
            break;
        }
        if dirty && !signals.debounce(config.debounce, &shutdown) {
            break;
        }
        if shutdown.is_cancelled() {
            break;
        }

        let batch_result = sync_codex_home_streaming_with_writer(
            &codex_home,
            &mut store,
            &shutdown,
            writer.as_ref(),
            |chunk| {
                if chunk.indexing_in_progress
                    && (chunk.new_events > 0 || !chunk.updated_session_ids.is_empty())
                {
                    send_batch_cancellable(&updates_tx, chunk, &shutdown);
                }
            },
        );
        match batch_result {
            Ok(batch) if batch.new_events > 0 || !batch.updated_session_ids.is_empty() => {
                send_batch_cancellable(&updates_tx, batch, &shutdown);
            }
            Ok(_) => {}
            Err(error) => {
                tracing::warn!("archive sync failed: {error}");
                if !shutdown.is_cancelled() {
                    send_batch_cancellable(&updates_tx, idle_batch(), &shutdown);
                }
            }
        }
    }
}
