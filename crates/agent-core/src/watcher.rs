//! Debounced filesystem watcher, byte-offset tailing, and bounded event bus.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::discovery::{discover_sources, DiscoveredArtifact, SourceArtifactKind};
use crate::error::CoreError;
use crate::index::{IndexStore, IndexedFileState};
use crate::model::{
    ArchiveUpdateBatch, CompatibilityStatus, SessionStatus, SessionSummary, SubagentLink,
};
use crate::parser::{
    parse_rollout_incremental_chunked, read_session_index_hints, ParsedRolloutBatch,
    SessionIndexHint, CODEX_PARSER_VERSION,
};
use crate::redact::Redactor;

const WATCHER_CHUNK_SIZE: usize = 2_000;
const PROGRESS_FLUSH_INTERVAL: Duration = Duration::from_millis(250);
const PROGRESS_FLUSH_FILES: usize = 6;
const SHUTDOWN_SENTINEL: &str = "__asv_sync_cancelled__";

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
    mut on_batch: F,
) -> Result<ArchiveUpdateBatch, CoreError>
where
    F: FnMut(ArchiveUpdateBatch),
{
    let mut report = discover_sources(codex_home)?;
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
        .map(|artifact| read_session_index_hints(&artifact.path))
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
        let previous = store
            .get_file_state(&artifact.file_key)?
            .or(store.get_file_state(&stable_key)?);
        if let Some(state) = previous.as_ref() {
            if state.size_bytes == artifact.size_bytes
                && state.mtime_ns == artifact.mtime_ns as u64
                && state.byte_offset >= artifact.size_bytes
                && state.parser_version == CODEX_PARSER_VERSION
            {
                continue;
            }
        }

        let existing = previous
            .as_ref()
            .map(|_| store.get_session_summary_by_source(&artifact.relative_path))
            .transpose()?
            .flatten();
        let old_summary = existing.as_ref().map(|(summary, _)| summary.clone());
        let mut subagents = existing
            .as_ref()
            .map(|(_, links)| links.clone())
            .unwrap_or_default();
        let mut is_first_chunk = true;
        let has_later_files = file_idx + 1 < total_rollouts;

        let stream_res = stream_artifact(
            &artifact,
            previous.as_ref(),
            old_summary.as_ref(),
            WATCHER_CHUNK_SIZE,
            |parsed, replacing| {
                if shutdown.is_cancelled() {
                    return Err(CoreError::invalid_argument(SHUTDOWN_SENTINEL));
                }
                let session_id = parsed.session_id.clone();
                let mut summary = merge_summary(
                    old_summary.as_ref(),
                    &parsed.summary,
                    parsed.summary.event_count,
                    replacing,
                );
                apply_hint(&mut summary, hints.get(&session_id));
                let redacted_summary = redactor.redact_summary(&summary).0;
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
                store.upsert_file_batch_with_mode(
                    &state,
                    &redacted_summary,
                    &redacted_events,
                    &subagents,
                    &fts_terms,
                    Some(replacing && is_first_chunk),
                )?;
                let added = u64::from(old_summary.is_none() && is_first_chunk);
                let chunk_len = redacted_events.len() as u64;
                progress.record_chunk(added, &session_id, chunk_len, chunk_parse_errors);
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

fn stream_artifact<F>(
    artifact: &DiscoveredArtifact,
    previous: Option<&IndexedFileState>,
    old_summary: Option<&SessionSummary>,
    chunk_size: usize,
    mut on_chunk: F,
) -> Result<(), CoreError>
where
    F: FnMut(ParsedRolloutBatch, bool) -> Result<(), CoreError>,
{
    let is_jsonl = artifact.kind == SourceArtifactKind::RolloutJsonl;
    let can_append = is_jsonl
        && previous.is_some_and(|state| {
            state.parser_version == CODEX_PARSER_VERSION && artifact.size_bytes >= state.byte_offset
        });
    if can_append {
        let state = previous.ok_or_else(|| CoreError::invalid_argument("missing rollout state"))?;
        let initial_id = old_summary.map(|summary| summary.id.as_str());
        let event_count = old_summary.map_or(0, |summary| summary.event_count);
        return parse_rollout_incremental_chunked(
            &artifact.path,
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
    parse_rollout_incremental_chunked(
        &artifact.path,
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

/// A cancellation primitive backed by a Tokio watch channel.
#[derive(Clone)]
pub struct ShutdownToken {
    sender: watch::Sender<bool>,
}
impl Default for ShutdownToken {
    fn default() -> Self {
        Self::new()
    }
}

impl ShutdownToken {
    pub fn new() -> Self {
        let (sender, _) = watch::channel(false);
        Self { sender }
    }
    pub fn cancel(&self) {
        let _ = self.sender.send(true);
    }
    pub fn is_cancelled(&self) -> bool {
        *self.sender.borrow()
    }
    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        let mut receiver = self.sender.subscribe();
        while receiver.changed().await.is_ok() {
            if *receiver.borrow() {
                return;
            }
        }
    }
}

/// A running archive synchronization task and its bounded update stream.
pub struct ArchiveWatcher {
    shutdown: ShutdownToken,
    trigger: mpsc::Sender<WatchSignal>,
    task: Option<JoinHandle<()>>,
}
#[derive(Debug, Clone, Copy)]
enum WatchSignal {
    Dirty,
    Poll,
}

impl ArchiveWatcher {
    pub async fn start(
        codex_home: PathBuf,
        db_path: PathBuf,
        config: WatcherConfig,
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
        let (trigger_tx, trigger_rx) = mpsc::channel(config.channel_capacity);
        let callback_tx = trigger_tx.clone();
        let mut filesystem_watcher =
            notify::recommended_watcher(move |result: Result<Event, notify::Error>| {
                if result.is_ok_and(|event| event.paths.iter().any(|path| is_archive_path(path))) {
                    let _ = callback_tx.try_send(WatchSignal::Dirty);
                }
            })
            .map_err(|error| {
                CoreError::database(format!("create archive watcher failed: {error}"))
            })?;
        filesystem_watcher
            .watch(&codex_home, RecursiveMode::Recursive)
            .map_err(|error| CoreError::database(format!("watch archive failed: {error}")))?;
        let shutdown = ShutdownToken::new();
        let task_shutdown = shutdown.clone();
        let task = tokio::spawn(run_watcher_task(
            codex_home,
            db_path,
            config,
            filesystem_watcher,
            trigger_rx,
            updates_tx,
            task_shutdown,
        ));
        Ok((
            Self {
                shutdown,
                trigger: trigger_tx,
                task: Some(task),
            },
            updates_rx,
        ))
    }
    pub fn trigger_rescan(&self) -> Result<(), CoreError> {
        self.trigger
            .try_send(WatchSignal::Dirty)
            .map_err(|error| CoreError::database(format!("trigger archive rescan failed: {error}")))
    }
    pub async fn shutdown(self) -> Result<(), CoreError> {
        let ArchiveWatcher { shutdown, task, .. } = self;
        shutdown.cancel();
        if let Some(mut task) = task {
            match tokio::time::timeout(Duration::from_millis(250), &mut task).await {
                Ok(result) => result.map_err(|error| {
                    CoreError::database(format!("join archive watcher failed: {error}"))
                })?,
                Err(_) => {
                    task.abort();
                    let _ = task.await;
                }
            }
        }
        Ok(())
    }

    pub fn shutdown_blocking(self) -> Result<(), CoreError> {
        let ArchiveWatcher { shutdown, task, .. } = self;
        shutdown.cancel();
        let Some(task) = task else {
            return Ok(());
        };
        task.abort();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            if matches!(
                handle.runtime_flavor(),
                tokio::runtime::RuntimeFlavor::CurrentThread
            ) {
                return Ok(());
            }
            tokio::task::block_in_place(|| handle.block_on(task)).map_err(|error| {
                CoreError::database(format!("join archive watcher failed: {error}"))
            })?;
        } else {
            let runtime = tokio::runtime::Runtime::new().map_err(|error| {
                CoreError::database(format!("create shutdown runtime failed: {error}"))
            })?;
            runtime.block_on(task).map_err(|error| {
                CoreError::database(format!("join archive watcher failed: {error}"))
            })?;
        }
        Ok(())
    }
}

async fn run_watcher_task(
    codex_home: PathBuf,
    db_path: PathBuf,
    config: WatcherConfig,
    _filesystem_watcher: RecommendedWatcher,
    mut trigger_rx: mpsc::Receiver<WatchSignal>,
    updates_tx: mpsc::Sender<ArchiveUpdateBatch>,
    shutdown: ShutdownToken,
) {
    let home_for_initial = codex_home.clone();
    let initial_shutdown = shutdown.clone();
    let tx_for_initial = updates_tx.clone();
    let initial_result = tokio::task::spawn_blocking(move || {
        let mut store = IndexStore::open(&db_path, CODEX_PARSER_VERSION)?;
        sync_codex_home_streaming(&home_for_initial, &mut store, &initial_shutdown, |batch| {
            if !initial_shutdown.is_cancelled() {
                let _ = tx_for_initial.blocking_send(batch);
            }
        })?;
        Ok::<_, CoreError>(store)
    })
    .await;

    let mut store = match initial_result {
        Ok(Ok(store)) => store,
        Ok(Err(error)) => {
            tracing::warn!("initial background sync failed: {error}");
            let _ = updates_tx
                .send(ArchiveUpdateBatch {
                    added_sessions: 0,
                    updated_session_ids: Vec::new(),
                    new_events: 0,
                    parse_errors: 0,
                    indexing_in_progress: false,
                })
                .await;
            return;
        }
        Err(error) => {
            tracing::warn!("initial background sync task panicked/cancelled: {error}");
            return;
        }
    };

    if shutdown.is_cancelled() {
        return;
    }

    let mut poll = tokio::time::interval(config.poll_fallback);
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let signal = tokio::select! {
            biased;
            _ = shutdown.cancelled() => break,
            signal = trigger_rx.recv() => match signal { Some(value) => value, None => break },
            _ = poll.tick() => WatchSignal::Poll,
        };
        if matches!(signal, WatchSignal::Dirty) {
            let debounce = tokio::time::sleep(config.debounce);
            tokio::pin!(debounce);
            loop {
                tokio::select! {
                    biased;
                    _ = shutdown.cancelled() => return,
                    _ = &mut debounce => break,
                    signal = trigger_rx.recv() => if signal.is_none() { return; },
                }
            }
            while trigger_rx.try_recv().is_ok() {}
        }
        let home = codex_home.clone();
        let sync_shutdown = shutdown.clone();
        let result = tokio::task::spawn_blocking(move || {
            let batch = sync_codex_home_streaming(&home, &mut store, &sync_shutdown, |_| {});
            (store, batch)
        })
        .await;
        let (returned_store, batch) = match result {
            Ok(value) => value,
            Err(error) => {
                tracing::warn!("archive sync task failed: {error}");
                return;
            }
        };
        store = returned_store;
        match batch {
            Ok(batch) if batch.new_events > 0 || !batch.updated_session_ids.is_empty() => {
                if updates_tx.send(batch).await.is_err() {
                    return;
                }
            }
            Ok(_) => {}
            Err(error) => tracing::warn!("archive sync failed: {error}"),
        }
    }
}
