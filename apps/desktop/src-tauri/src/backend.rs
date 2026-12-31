//! Desktop host state and IPC implementations.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    Arc, Mutex,
};

use agent_core::discovery::{
    discover_sources, ensure_outside_codex_home as core_ensure_outside_codex_home,
    resolve_codex_home, CodexHomeOrigin, DiscoveryEnv, SourceArtifactKind,
};
use agent_core::error::CoreError;
use agent_core::export::{preview_export as build_export_preview, write_export_file};
use agent_core::index::IndexStore;
use agent_core::model::{
    AppDiagnostics, ArchiveUpdateBatch, ExportFormat, ExportPreview, SearchHit, SessionDetailPage,
    SessionStatus, SessionSummary, SourceDiagnostics, StatsOverview,
};
use agent_core::parser::CODEX_PARSER_VERSION;
use agent_core::redact::{sha256_hex, Redactor};
use agent_core::watcher::{sync_codex_home_once, ArchiveWatcher, DbWriteActor, WatcherConfig};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{Emitter, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

const ARCHIVE_UPDATED: &str = "archive://updated";
const PREVIEW_STRING_LIMIT: usize = 131_072;
const MAX_POOLED_READ_CONNS: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppStateDto {
    pub version: String,
    pub platform: String,
    pub codex_home_display: Option<String>,
    pub diagnostics: AppDiagnostics,
    pub indexing_in_progress: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListSessionsResult {
    pub sessions: Vec<SessionSummary>,
    pub total: u64,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchSessionsResult {
    pub hits: Vec<SearchHit>,
    pub total: u64,
    pub next_cursor: Option<String>,
}

/// A rectangle in physical screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// A monitor work area in physical screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Active watcher handle paired with its dedicated OS relay thread.
pub struct ActiveWatcher {
    watcher: ArchiveWatcher,
    relay: std::thread::JoinHandle<()>,
}

struct ReadConnPool {
    db_path: PathBuf,
    idle: Mutex<Vec<IndexStore>>,
}

impl ReadConnPool {
    fn new(db_path: PathBuf, initial: IndexStore) -> Self {
        Self {
            db_path,
            idle: Mutex::new(vec![initial]),
        }
    }

    fn acquire(&self) -> Result<PooledStore<'_>, String> {
        let cached = self
            .idle
            .lock()
            .map_err(|_| "index read pool lock poisoned".to_owned())?
            .pop();
        let store = match cached {
            Some(existing) => existing,
            None => IndexStore::open_read_only(&self.db_path, CODEX_PARSER_VERSION)
                .map_err(core_error)?,
        };
        Ok(PooledStore {
            pool: self,
            store: Some(store),
        })
    }

    fn release(&self, store: IndexStore) {
        if let Ok(mut idle) = self.idle.lock() {
            if idle.len() < MAX_POOLED_READ_CONNS {
                idle.push(store);
            }
        }
    }
}

struct PooledStore<'a> {
    pool: &'a ReadConnPool,
    store: Option<IndexStore>,
}

impl PooledStore<'_> {
    fn get(&self) -> Result<&IndexStore, String> {
        self.store
            .as_ref()
            .ok_or_else(|| "pooled store is unavailable".to_owned())
    }

    fn get_mut(&mut self) -> Result<&mut IndexStore, String> {
        self.store
            .as_mut()
            .ok_or_else(|| "pooled store is unavailable".to_owned())
    }
}

impl Drop for PooledStore<'_> {
    fn drop(&mut self) {
        if let Some(store) = self.store.take() {
            self.pool.release(store);
        }
    }
}

#[derive(Debug, Clone)]
struct PreviewTicket {
    digest: String,
    home_epoch: u64,
}

#[derive(Debug, Clone)]
struct CachedDiagnostics {
    epoch: u64,
    home: Option<PathBuf>,
    diagnostics: SourceDiagnostics,
}

struct ActiveExportGuard<'a>(&'a AtomicUsize);

impl Drop for ActiveExportGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Pure host state. The Codex source path is never used as an index path.
pub struct DesktopBackend {
    pub codex_home: Option<PathBuf>,
    pub db_path: PathBuf,
    read_pool: ReadConnPool,
    pub writer: Arc<DbWriteActor>,
    pub lifecycle_lock: Arc<tokio::sync::Mutex<()>>,
    pub watcher: Arc<Mutex<Option<ActiveWatcher>>>,
    watcher_generation: Arc<AtomicU64>,
    shutting_down: Arc<AtomicBool>,
    pub indexing_in_progress: Arc<AtomicBool>,
    codex_home_state: Arc<Mutex<(u64, Option<PathBuf>)>>,
    home_epoch: Arc<AtomicU64>,
    active_exports: Arc<AtomicUsize>,
    last_error: Arc<Mutex<Option<String>>>,
    cached_source_diagnostics: Arc<Mutex<Option<CachedDiagnostics>>>,
    previewed_exports: Arc<Mutex<HashMap<(String, String), PreviewTicket>>>,
}

impl DesktopBackend {
    pub fn new(codex_home: Option<PathBuf>, db_path: PathBuf) -> Result<Self, String> {
        if let Some(home) = codex_home.as_deref() {
            ensure_outside_codex_home(&db_path, home)?;
        }
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                CoreError::io("create index directory", parent, error).to_string()
            })?;
        }
        let writer = DbWriteActor::open(db_path.clone(), CODEX_PARSER_VERSION.to_owned())
            .map_err(core_error)?;
        let initial_reader =
            IndexStore::open_read_only(&db_path, CODEX_PARSER_VERSION).map_err(core_error)?;
        Ok(Self {
            codex_home: codex_home.clone(),
            read_pool: ReadConnPool::new(db_path.clone(), initial_reader),
            db_path,
            writer: Arc::new(writer),
            lifecycle_lock: Arc::new(tokio::sync::Mutex::new(())),
            watcher: Arc::new(Mutex::new(None)),
            watcher_generation: Arc::new(AtomicU64::new(0)),
            shutting_down: Arc::new(AtomicBool::new(false)),
            indexing_in_progress: Arc::new(AtomicBool::new(false)),
            codex_home_state: Arc::new(Mutex::new((0, codex_home))),
            home_epoch: Arc::new(AtomicU64::new(0)),
            active_exports: Arc::new(AtomicUsize::new(0)),
            last_error: Arc::new(Mutex::new(None)),
            cached_source_diagnostics: Arc::new(Mutex::new(None)),
            previewed_exports: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn current_codex_home(&self) -> Option<PathBuf> {
        self.codex_home_snapshot().1
    }

    fn codex_home_snapshot(&self) -> (u64, Option<PathBuf>) {
        self.codex_home_state
            .lock()
            .map(|state| (state.0, state.1.clone()))
            .unwrap_or_else(|_| (self.home_epoch.load(Ordering::Acquire), None))
    }

    pub fn sync_once(&self) -> Result<ArchiveUpdateBatch, String> {
        let home = self
            .current_codex_home()
            .ok_or_else(|| "codex_home is not configured".to_owned())?;
        self.invalidate_source_diagnostics();
        self.indexing_in_progress.store(true, Ordering::Release);
        let result = self
            .writer
            .run(move |writer| sync_codex_home_once(&home, writer))
            .map_err(core_error);
        self.indexing_in_progress.store(false, Ordering::Release);
        if let Err(error) = &result {
            self.set_last_error(error.clone());
        }
        result
    }

    pub fn rebuild_index_sync(&self) -> Result<ArchiveUpdateBatch, String> {
        self.invalidate_source_diagnostics();
        self.indexing_in_progress.store(true, Ordering::Release);
        let home = self.current_codex_home();
        let result = self
            .writer
            .run(move |writer| {
                writer.rebuild_reset()?;
                match home {
                    Some(home) => sync_codex_home_once(&home, writer),
                    None => Ok(idle_archive_batch()),
                }
            })
            .map_err(core_error);
        self.indexing_in_progress.store(false, Ordering::Release);
        if let Err(error) = &result {
            self.set_last_error(error.clone());
        }
        result
    }

    pub fn app_state(&self) -> Result<AppStateDto, String> {
        let (epoch, home) = self.codex_home_snapshot();
        let display = home.as_deref().map(agent_core::error::safe_path_display);
        let mut diagnostics = self
            .read_pool
            .acquire()?
            .get()?
            .diagnostics(display.clone(), self.last_error_value())
            .map_err(core_error)?;
        diagnostics.source = self.cached_or_refresh_source_diagnostics(epoch, home.as_deref());
        Ok(AppStateDto {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            platform: std::env::consts::OS.to_owned(),
            codex_home_display: display,
            diagnostics,
            indexing_in_progress: self.indexing_in_progress.load(Ordering::Acquire),
        })
    }

    fn invalidate_source_diagnostics(&self) {
        if let Ok(mut cached) = self.cached_source_diagnostics.lock() {
            *cached = None;
        }
    }

    fn cached_or_refresh_source_diagnostics(
        &self,
        epoch_before: u64,
        home: Option<&Path>,
    ) -> SourceDiagnostics {
        let home_key = home.map(Path::to_path_buf);
        if let Ok(cached) = self.cached_source_diagnostics.lock() {
            if let Some(entry) = cached.as_ref() {
                if entry.epoch == epoch_before
                    && entry.home == home_key
                    && self.home_epoch.load(Ordering::Acquire) == epoch_before
                {
                    return entry.diagnostics.clone();
                }
            }
        }
        let fresh = self.source_diagnostics(home);
        if self.home_epoch.load(Ordering::Acquire) == epoch_before {
            if let Ok(mut cached) = self.cached_source_diagnostics.lock() {
                if self.home_epoch.load(Ordering::Acquire) == epoch_before {
                    *cached = Some(CachedDiagnostics {
                        epoch: epoch_before,
                        home: home_key,
                        diagnostics: fresh.clone(),
                    });
                }
            }
            return fresh;
        }
        let (_, latest_home) = self.codex_home_snapshot();
        self.source_diagnostics(latest_home.as_deref())
    }

    fn source_diagnostics(&self, home: Option<&Path>) -> SourceDiagnostics {
        let Some(home) = home else {
            return SourceDiagnostics::default();
        };
        let mut diagnostics = SourceDiagnostics {
            root_found: fs::symlink_metadata(home)
                .map(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
                .unwrap_or(false),
            ..SourceDiagnostics::default()
        };
        diagnostics.origin = resolve_codex_home(&DiscoveryEnv {
            explicit_root: Some(home.to_path_buf()),
            ..DiscoveryEnv::default()
        })
        .ok()
        .map(|resolution| match resolution.source {
            CodexHomeOrigin::Explicit => "explicit".to_owned(),
            CodexHomeOrigin::EnvVar => "env_var".to_owned(),
            CodexHomeOrigin::HomeFallback => "home_fallback".to_owned(),
        });
        match discover_sources(home) {
            Ok(report) => {
                diagnostics.root_found = true;
                diagnostics.sessions_found = report
                    .rollouts
                    .iter()
                    .any(|artifact| artifact.relative_path.starts_with("sessions/"));
                diagnostics.archived_sessions_found = report
                    .rollouts
                    .iter()
                    .any(|artifact| artifact.relative_path.starts_with("archived_sessions/"));
                diagnostics.rollout_files = report
                    .rollouts
                    .iter()
                    .filter(|artifact| artifact.relative_path.starts_with("sessions/"))
                    .count() as u64;
                diagnostics.archived_rollout_files = report
                    .rollouts
                    .iter()
                    .filter(|artifact| artifact.relative_path.starts_with("archived_sessions/"))
                    .count() as u64;
                diagnostics.session_index_found = report.session_index.is_some();
                diagnostics.state_sqlite_found = report
                    .metadata_hints
                    .iter()
                    .any(|artifact| artifact.kind == SourceArtifactKind::StateSqlite);
                diagnostics.warnings = report.warnings;
            }
            Err(error) => diagnostics
                .warnings
                .push(Redactor::redact_diagnostic_text(&error.to_string())),
        }
        diagnostics
    }

    pub fn list_sessions(
        &self,
        query: Option<String>,
        filter: Option<SessionStatus>,
        limit: Option<u32>,
        cursor: Option<String>,
    ) -> Result<ListSessionsResult, String> {
        let page_limit = limit.unwrap_or(50).clamp(1, 200);
        let offset = parse_cursor(cursor.as_deref())?;
        let pooled = self.read_pool.acquire()?;
        let (raw_sessions, total) = pooled
            .get()?
            .list_sessions_paged(query.as_deref(), filter, page_limit, offset)
            .map_err(core_error)?;
        drop(pooled);
        let redactor = Redactor::shared().map_err(core_error)?;
        let sessions = raw_sessions
            .iter()
            .map(|summary| redactor.redact_summary(summary).0)
            .collect::<Vec<_>>();
        let next_cursor = if offset.saturating_add(sessions.len() as u64) < total {
            Some((offset + sessions.len() as u64).to_string())
        } else {
            None
        };
        Ok(ListSessionsResult {
            sessions,
            total,
            next_cursor,
        })
    }

    pub fn session_detail(
        &self,
        session_id: &str,
        offset: Option<u64>,
        limit: Option<u64>,
    ) -> Result<SessionDetailPage, String> {
        let offset = offset.unwrap_or(0);
        let limit = limit.unwrap_or(500).min(2_000);
        let pooled = self.read_pool.acquire()?;
        let page = pooled
            .get()?
            .get_session_detail(session_id, offset, limit)
            .map_err(core_error)?
            .ok_or_else(|| "session not found".to_owned())?;
        drop(pooled);
        let redactor = Redactor::shared().map_err(core_error)?;
        Ok(redactor
            .redact_detail_page(page, Some(PREVIEW_STRING_LIMIT))
            .0)
    }

    pub fn event_raw(&self, session_id: &str, event_id: &str) -> Result<Value, String> {
        let pooled = self.read_pool.acquire()?;
        let raw = pooled
            .get()?
            .get_event_raw_for_session(session_id, event_id)
            .map_err(core_error)?
            .ok_or_else(|| "event not found".to_owned())?;
        drop(pooled);
        let redactor = Redactor::shared().map_err(core_error)?;
        Ok(redactor.redact_json(&raw, &["raw"]).0)
    }

    pub fn search_sessions(
        &self,
        query: &str,
        limit: Option<u32>,
        cursor: Option<String>,
    ) -> Result<SearchSessionsResult, String> {
        let page_limit = limit.unwrap_or(50).clamp(1, 200);
        let offset = parse_cursor(cursor.as_deref())?;
        let home = self.current_codex_home();
        let (hits, total) = self
            .read_pool
            .acquire()?
            .get()?
            .search_events_paged(query, None, home.as_deref(), page_limit, offset)
            .map_err(core_error)?;
        let next_cursor = if offset.saturating_add(hits.len() as u64) < total {
            Some((offset + hits.len() as u64).to_string())
        } else {
            None
        };
        Ok(SearchSessionsResult {
            hits,
            total,
            next_cursor,
        })
    }

    pub fn stats_overview(&self) -> Result<StatsOverview, String> {
        self.read_pool
            .acquire()?
            .get()?
            .compute_stats_overview()
            .map_err(core_error)
    }

    pub fn preview_export_for(
        &self,
        session_id: &str,
        format: ExportFormat,
    ) -> Result<ExportPreview, String> {
        let (epoch_before, _) = self.codex_home_snapshot();
        let mut pooled = self.read_pool.acquire()?;
        let full_page = pooled
            .get_mut()?
            .get_session_detail_for_export(session_id)
            .map_err(core_error)?
            .ok_or_else(|| "session not found".to_owned())?;
        drop(pooled);
        let redactor = Redactor::shared().map_err(core_error)?;
        let redacted = redactor.redact_detail_page(full_page, None).0;
        let preview = build_export_preview(&redacted, format, redactor).map_err(core_error)?;
        let digest = content_digest(&preview.content);
        if self.home_epoch.load(Ordering::Acquire) != epoch_before {
            return Err("codex_home changed during preview; reopen preview".to_owned());
        }
        if let Ok(mut tickets) = self.previewed_exports.lock() {
            tickets.insert(
                (session_id.to_owned(), format_key(format).to_owned()),
                PreviewTicket {
                    digest,
                    home_epoch: epoch_before,
                },
            );
        }
        Ok(preview)
    }

    pub fn export_to_path(
        &self,
        session_id: &str,
        format: ExportFormat,
        destination: &Path,
        confirmed: bool,
    ) -> Result<(), String> {
        if !confirmed {
            return Err("export requires confirmed redaction preview".to_owned());
        }
        self.active_exports.fetch_add(1, Ordering::SeqCst);
        let _export_guard = ActiveExportGuard(&self.active_exports);
        let (epoch_snapshot, home_snapshot) = self.codex_home_snapshot();
        if self.home_epoch.load(Ordering::SeqCst) != epoch_snapshot {
            return Err(
                "codex_home changed during export; reopen preview before exporting".to_owned(),
            );
        }

        let key = (session_id.to_owned(), format_key(format).to_owned());
        let expected_ticket = self
            .previewed_exports
            .lock()
            .map_err(|_| "preview ticket lock poisoned".to_owned())?
            .get(&key)
            .cloned()
            .ok_or_else(|| "export requires reviewing the redaction preview first".to_owned())?;
        if expected_ticket.home_epoch != epoch_snapshot {
            return Err(
                "codex_home changed after preview; reopen preview before exporting".to_owned(),
            );
        }
        if let Some(home) = home_snapshot.as_deref() {
            ensure_outside_codex_home(destination, home)?;
        }

        let mut pooled = self.read_pool.acquire()?;
        let full_page = pooled
            .get_mut()?
            .get_session_detail_for_export(session_id)
            .map_err(core_error)?
            .ok_or_else(|| "session not found".to_owned())?;
        drop(pooled);
        let redactor = Redactor::shared().map_err(core_error)?;
        let redacted = redactor.redact_detail_page(full_page, None).0;
        let preview = build_export_preview(&redacted, format, redactor).map_err(core_error)?;
        if content_digest(&preview.content) != expected_ticket.digest {
            return Err(
                "session content changed after preview; reopen preview before exporting".to_owned(),
            );
        }
        if self.home_epoch.load(Ordering::SeqCst) != epoch_snapshot {
            return Err("codex_home changed before writing export; reopen preview".to_owned());
        }
        write_export_file(destination, &preview, home_snapshot.as_deref()).map_err(core_error)?;
        if let Ok(mut tickets) = self.previewed_exports.lock() {
            tickets.remove(&key);
        }
        Ok(())
    }

    pub fn set_codex_home(&self, path: PathBuf) -> Result<(), String> {
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            CoreError::io("inspect selected codex_home", &path, error).to_string()
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err("selected codex_home is not a directory".to_owned());
        }
        ensure_outside_codex_home(&self.db_path, &path)?;
        {
            let mut home = self
                .codex_home_state
                .lock()
                .map_err(|_| "codex_home lock poisoned".to_owned())?;
            if self.active_exports.load(Ordering::SeqCst) > 0 {
                return Err("cannot switch CODEX_HOME while an export is in progress".to_owned());
            }
            let next_epoch = self.home_epoch.fetch_add(1, Ordering::SeqCst) + 1;
            if self.active_exports.load(Ordering::SeqCst) > 0 {
                return Err("cannot switch CODEX_HOME while an export is in progress".to_owned());
            }
            *home = (next_epoch, Some(path));
        }
        if let Ok(mut tickets) = self.previewed_exports.lock() {
            tickets.clear();
        }
        self.invalidate_source_diagnostics();
        Ok(())
    }

    fn set_last_error(&self, error: String) {
        if let Ok(mut last_error) = self.last_error.lock() {
            *last_error = Some(error);
        }
    }

    fn last_error_value(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|error| error.clone())
    }
}

/// Reject data, index, or export paths placed inside `codex_home` so source directories remain strictly read-only.
pub fn ensure_outside_codex_home(candidate: &Path, codex_home: &Path) -> Result<(), String> {
    core_ensure_outside_codex_home(candidate, codex_home).map_err(core_error)
}

fn core_error(error: CoreError) -> String {
    error.to_string()
}

fn parse_cursor(cursor: Option<&str>) -> Result<u64, String> {
    cursor
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| "cursor must be a non-negative integer".to_owned())
}

fn format_key(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Json => "json",
        ExportFormat::Markdown => "markdown",
    }
}

fn content_digest(text: &str) -> String {
    format!("{}:{}", text.len(), sha256_hex(text.as_bytes()))
}

pub fn validate_safe_url(url: &str) -> Result<(), String> {
    if url.is_empty()
        || url.starts_with('-')
        || url.starts_with('/')
        || url
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err("URL must be a non-empty HTTP(S) URL".to_owned());
    }
    let lower = url.to_ascii_lowercase();
    let rest = if let Some(value) = lower.strip_prefix("https://") {
        value
    } else if let Some(value) = lower.strip_prefix("http://") {
        value
    } else {
        return Err("only HTTP(S) URLs are allowed".to_owned());
    };
    if rest.is_empty()
        || rest.starts_with('/')
        || rest.starts_with('-')
        || rest.starts_with('?')
        || rest.starts_with('#')
    {
        return Err("URL must include a host".to_owned());
    }
    Ok(())
}

pub fn is_rect_within_workarea(rect: WindowRect, workareas: &[WorkArea]) -> bool {
    if rect.width == 0 || rect.height == 0 {
        return false;
    }
    let right = i64::from(rect.x) + i64::from(rect.width);
    let bottom = i64::from(rect.y) + i64::from(rect.height);
    workareas.iter().any(|area| {
        if area.width == 0 || area.height == 0 {
            return false;
        }
        let area_right = i64::from(area.x) + i64::from(area.width);
        let area_bottom = i64::from(area.y) + i64::from(area.height);
        i64::from(rect.x).max(i64::from(area.x)) < right.min(area_right)
            && i64::from(rect.y).max(i64::from(area.y)) < bottom.min(area_bottom)
    })
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    validate_safe_url(url)?;
    let mut command = if cfg!(target_os = "windows") {
        let mut command = Command::new("rundll32.exe");
        command.args(["url.dll,FileProtocolHandler", url]);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = Command::new("open");
        command.arg("--").arg(url);
        command
    } else {
        let mut command = Command::new("xdg-open");
        command.arg("--").arg(url);
        command
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("failed to open URL: {error}"))
}

pub fn open_directory(path: &Path) -> Result<(), String> {
    if !path.is_dir() {
        return Err("codex_home is unavailable".to_owned());
    }
    let path = path.to_string_lossy().to_string();
    let mut command = if cfg!(target_os = "windows") {
        let mut command = Command::new("explorer.exe");
        command.arg(&path);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = Command::new("open");
        command.arg("--").arg(&path);
        command
    } else {
        let mut command = Command::new("xdg-open");
        command.arg("--").arg(&path);
        command
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("failed to open directory: {error}"))
}

pub fn window_min(scale: u32) -> (f64, f64) {
    let scale = scale.clamp(80, 150) as f64 / 100.0;
    (720.0 * scale, 520.0 * scale)
}

pub fn file_path_to_path(file_path: FilePath) -> Result<PathBuf, String> {
    file_path
        .into_path()
        .map_err(|error| format!("invalid selected path: {error}"))
}

pub fn resolved_codex_home() -> Option<PathBuf> {
    resolve_codex_home(&DiscoveryEnv::from_process())
        .ok()
        .map(|value| value.root)
        .filter(|root| root.is_dir())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_app_state(state: State<'_, Arc<DesktopBackend>>) -> Result<AppStateDto, String> {
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.app_state())
        .await
        .map_err(|error| format!("app state task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_sessions(
    state: State<'_, Arc<DesktopBackend>>,
    query: Option<String>,
    filter: Option<SessionStatus>,
    limit: Option<u32>,
    cursor: Option<String>,
) -> Result<ListSessionsResult, String> {
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.list_sessions(query, filter, limit, cursor))
        .await
        .map_err(|error| format!("list sessions task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_session_detail(
    state: State<'_, Arc<DesktopBackend>>,
    session_id: String,
    offset: Option<u64>,
    limit: Option<u64>,
) -> Result<SessionDetailPage, String> {
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.session_detail(&session_id, offset, limit))
        .await
        .map_err(|error| format!("session detail task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_event_raw(
    state: State<'_, Arc<DesktopBackend>>,
    session_id: String,
    event_id: String,
) -> Result<Value, String> {
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.event_raw(&session_id, &event_id))
        .await
        .map_err(|error| format!("event raw task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn search_sessions(
    state: State<'_, Arc<DesktopBackend>>,
    query: String,
    limit: Option<u32>,
    cursor: Option<String>,
) -> Result<SearchSessionsResult, String> {
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.search_sessions(&query, limit, cursor))
        .await
        .map_err(|error| format!("search sessions task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn select_codex_home<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Arc<DesktopBackend>>,
) -> Result<Option<String>, String> {
    let picker_app = app.clone();
    let picked =
        tokio::task::spawn_blocking(move || picker_app.dialog().file().blocking_pick_folder())
            .await
            .map_err(|error| format!("directory picker failed: {error}"))?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = file_path_to_path(picked)?;
    state.set_codex_home(path.clone())?;
    restart_archive_watcher(app.clone(), Arc::clone(&state)).await?;
    let display = agent_core::error::safe_path_display(&path);
    Ok(Some(display))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rebuild_index<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Arc<DesktopBackend>>,
) -> Result<(), String> {
    let _lifecycle = state.lifecycle_lock.lock().await;
    if state.shutting_down.load(Ordering::Acquire) {
        return Err("application is shutting down".to_owned());
    }
    state.watcher_generation.fetch_add(1, Ordering::AcqRel);
    let previous = state
        .watcher
        .lock()
        .map_err(|_| "watcher lock poisoned".to_owned())?
        .take();
    if let Some(previous) = previous {
        let shutdown_result = previous.watcher.shutdown().await;
        let _ = tokio::task::spawn_blocking(move || previous.relay.join()).await;
        if let Err(error) = shutdown_result {
            let message = core_error(error);
            state.indexing_in_progress.store(false, Ordering::Release);
            state.set_last_error(message.clone());
            emit_archive_update(&app, &idle_archive_batch());
            return Err(message);
        }
    }

    state.invalidate_source_diagnostics();
    let writer = Arc::clone(&state.writer);
    let progress = Arc::clone(&state.indexing_in_progress);
    let home_present = state.current_codex_home().is_some();
    progress.store(home_present, Ordering::Release);

    let reset_res = tokio::task::spawn_blocking(move || {
        writer
            .run(|writer_store| writer_store.rebuild_reset())
            .map_err(core_error)
    })
    .await
    .map_err(|error| format!("rebuild task failed: {error}"))?;

    if let Err(error) = reset_res {
        progress.store(false, Ordering::Release);
        state.set_last_error(error.clone());
        emit_archive_update(&app, &idle_archive_batch());
        return Err(error);
    }

    emit_archive_update(
        &app,
        &ArchiveUpdateBatch {
            added_sessions: 0,
            updated_session_ids: Vec::new(),
            new_events: 0,
            parse_errors: 0,
            indexing_in_progress: home_present,
        },
    );

    if home_present {
        if let Err(error) = start_archive_watcher_locked(app.clone(), Arc::clone(&*state)).await {
            state.indexing_in_progress.store(false, Ordering::Release);
            state.set_last_error(error.clone());
            emit_archive_update(&app, &idle_archive_batch());
            return Err(error);
        }
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn preview_export(
    state: State<'_, Arc<DesktopBackend>>,
    session_id: String,
    format: ExportFormat,
    confirmed: bool,
    destination: Option<String>,
) -> Result<ExportPreview, String> {
    let _ = (confirmed, destination);
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.preview_export_for(&session_id, format))
        .await
        .map_err(|error| format!("preview export task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn export_session<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Arc<DesktopBackend>>,
    session_id: String,
    format: ExportFormat,
    destination: Option<String>,
    confirmed: bool,
) -> Result<(), String> {
    if !confirmed {
        return Err("export requires confirmed redaction preview".to_owned());
    }
    let path = match destination {
        Some(value) if !value.trim().is_empty() => PathBuf::from(value),
        _ => {
            let picker_app = app.clone();
            let selected = tokio::task::spawn_blocking(move || {
                picker_app.dialog().file().blocking_save_file()
            })
            .await
            .map_err(|error| format!("save dialog failed: {error}"))?
            .ok_or_else(|| "export cancelled".to_owned())?;
            file_path_to_path(selected)?
        }
    };
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.export_to_path(&session_id, format, &path, true))
        .await
        .map_err(|error| format!("export task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_stats_overview(
    state: State<'_, Arc<DesktopBackend>>,
) -> Result<StatsOverview, String> {
    let backend = Arc::clone(&*state);
    tokio::task::spawn_blocking(move || backend.stats_overview())
        .await
        .map_err(|error| format!("stats task failed: {error}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_safe_url(url: String) -> Result<(), String> {
    open_external_url(&url)
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_codex_home(state: State<'_, Arc<DesktopBackend>>) -> Result<(), String> {
    open_directory(
        &state
            .current_codex_home()
            .ok_or_else(|| "codex_home is unavailable".to_owned())?,
    )
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_ui_scale(window: tauri::Window, scale: u32) -> Result<(), String> {
    let (width, height) = window_min(scale);
    window
        .set_min_size(Some(tauri::LogicalSize::new(width, height)))
        .map_err(|error| format!("failed to set minimum window size: {error}"))
}

pub fn emit_archive_update<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    batch: &ArchiveUpdateBatch,
) {
    let _ = app.emit(ARCHIVE_UPDATED, batch);
}

pub async fn start_archive_watcher<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    backend: Arc<DesktopBackend>,
) -> Result<(), String> {
    let _lifecycle = backend.lifecycle_lock.lock().await;
    start_archive_watcher_locked(app, Arc::clone(&backend)).await
}

async fn start_archive_watcher_locked<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    backend: Arc<DesktopBackend>,
) -> Result<(), String> {
    if backend.shutting_down.load(Ordering::Acquire) {
        backend.indexing_in_progress.store(false, Ordering::Release);
        return Ok(());
    }
    backend.watcher_generation.fetch_add(1, Ordering::AcqRel);
    let previous = backend
        .watcher
        .lock()
        .map_err(|_| "watcher lock poisoned".to_owned())?
        .take();
    if let Some(previous) = previous {
        let shutdown_result = previous.watcher.shutdown().await;
        let _ = tokio::task::spawn_blocking(move || previous.relay.join()).await;
        if let Err(error) = shutdown_result {
            let message = core_error(error);
            backend.indexing_in_progress.store(false, Ordering::Release);
            backend.set_last_error(message.clone());
            emit_archive_update(&app, &idle_archive_batch());
            return Err(message);
        }
    }
    let Some(home) = backend.current_codex_home() else {
        backend.indexing_in_progress.store(false, Ordering::Release);
        return Ok(());
    };
    if backend.shutting_down.load(Ordering::Acquire) {
        backend.indexing_in_progress.store(false, Ordering::Release);
        return Ok(());
    }
    backend.indexing_in_progress.store(true, Ordering::Release);
    let my_gen = backend.watcher_generation.fetch_add(1, Ordering::AcqRel) + 1;
    let (watcher, mut updates) = match ArchiveWatcher::start_with_writer(
        home,
        backend.db_path.clone(),
        WatcherConfig::default(),
        Some(Arc::clone(&backend.writer)),
    )
    .await
    {
        Ok(pair) => pair,
        Err(error) => {
            backend.indexing_in_progress.store(false, Ordering::Release);
            let message = core_error(error);
            backend.set_last_error(message.clone());
            emit_archive_update(&app, &idle_archive_batch());
            return Err(message);
        }
    };
    if backend.shutting_down.load(Ordering::Acquire) {
        let _ = watcher.shutdown().await;
        backend.indexing_in_progress.store(false, Ordering::Release);
        return Ok(());
    }
    let backend_events = Arc::clone(&backend);
    let gen_counter = Arc::clone(&backend.watcher_generation);
    let shutdown_flag = Arc::clone(&backend.shutting_down);
    let app_events = app.clone();
    let relay = std::thread::Builder::new()
        .name("asv-desktop-relay".to_owned())
        .spawn(move || {
            while let Some(batch) = updates.blocking_recv() {
                if shutdown_flag.load(Ordering::Acquire)
                    || gen_counter.load(Ordering::Acquire) != my_gen
                {
                    break;
                }
                backend_events
                    .indexing_in_progress
                    .store(batch.indexing_in_progress, Ordering::Release);
                backend_events.invalidate_source_diagnostics();
                emit_archive_update(&app_events, &batch);
            }
            if !shutdown_flag.load(Ordering::Acquire)
                && gen_counter.load(Ordering::Acquire) == my_gen
                && backend_events
                    .indexing_in_progress
                    .swap(false, Ordering::AcqRel)
            {
                emit_archive_update(&app_events, &idle_archive_batch());
            }
        })
        .map_err(|error| format!("spawn archive relay thread failed: {error}"))?;
    {
        let mut slot = backend
            .watcher
            .lock()
            .map_err(|_| "watcher lock poisoned".to_owned())?;
        if !backend.shutting_down.load(Ordering::Acquire)
            && backend.watcher_generation.load(Ordering::Acquire) == my_gen
        {
            *slot = Some(ActiveWatcher { watcher, relay });
            return Ok(());
        }
    }
    let _ = watcher.shutdown().await;
    let _ = tokio::task::spawn_blocking(move || relay.join()).await;
    backend.indexing_in_progress.store(false, Ordering::Release);
    Ok(())
}

fn idle_archive_batch() -> ArchiveUpdateBatch {
    ArchiveUpdateBatch {
        added_sessions: 0,
        updated_session_ids: Vec::new(),
        new_events: 0,
        parse_errors: 0,
        indexing_in_progress: false,
    }
}

pub async fn restart_archive_watcher<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    backend: Arc<DesktopBackend>,
) -> Result<(), String> {
    let _lifecycle = backend.lifecycle_lock.lock().await;
    start_archive_watcher_locked(app, Arc::clone(&backend)).await
}

pub fn shutdown_archive_watcher(backend: &DesktopBackend) {
    let active = {
        let Ok(mut slot) = backend.watcher.lock() else {
            backend.shutting_down.store(true, Ordering::SeqCst);
            backend.watcher_generation.fetch_add(1, Ordering::SeqCst);
            backend.writer.shutdown();
            backend.indexing_in_progress.store(false, Ordering::Release);
            return;
        };
        backend.shutting_down.store(true, Ordering::SeqCst);
        backend.watcher_generation.fetch_add(1, Ordering::SeqCst);
        slot.take()
    };
    if let Some(active) = active {
        // Stopping the watcher thread drops `updates_tx`, waking `blocking_recv()` on all runtimes.
        let _ = active.watcher.shutdown_blocking();
        let _ = active.relay.join();
    }
    backend.writer.shutdown();
    backend.indexing_in_progress.store(false, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::{shutdown_archive_watcher, ActiveWatcher, DesktopBackend};
    use agent_core::watcher::{ArchiveWatcher, WatcherConfig};
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    #[tokio::test(flavor = "current_thread")]
    async fn shutdown_archive_watcher_joins_relay_on_current_thread() {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("codex-home");
        std::fs::create_dir_all(home.join("sessions/2026/12/31")).expect("sessions");
        let db = dir.path().join("app-data").join("index.sqlite");
        let backend = DesktopBackend::new(Some(home.clone()), db.clone()).expect("backend");
        let (watcher, mut updates) = ArchiveWatcher::start_with_writer(
            home,
            db,
            WatcherConfig::default(),
            Some(std::sync::Arc::clone(&backend.writer)),
        )
        .await
        .expect("start watcher");
        let relay = std::thread::Builder::new()
            .name("asv-test-relay".to_owned())
            .spawn(move || while updates.blocking_recv().is_some() {})
            .expect("spawn relay");
        *backend.watcher.lock().expect("lock") = Some(ActiveWatcher { watcher, relay });

        let started = Instant::now();
        shutdown_archive_watcher(&backend);
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(backend.watcher.lock().expect("lock").is_none());
        assert!(!backend.indexing_in_progress.load(Ordering::Acquire));
    }
}
