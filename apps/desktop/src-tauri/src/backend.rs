//! Desktop host state and IPC implementations.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, MutexGuard,
};

use agent_core::discovery::{resolve_codex_home, DiscoveryEnv};
use agent_core::error::CoreError;
use agent_core::export::{preview_export as build_export_preview, write_export_file};
use agent_core::index::IndexStore;
use agent_core::model::{
    AppDiagnostics, ArchiveUpdateBatch, ExportFormat, ExportPreview, SearchHit, SessionDetailPage,
    SessionStatus, SessionSummary, StatsOverview, SubagentLink,
};
use agent_core::parser::CODEX_PARSER_VERSION;
use agent_core::redact::Redactor;
use agent_core::watcher::{sync_codex_home_once, ArchiveWatcher, WatcherConfig};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{Emitter, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

const ARCHIVE_UPDATED: &str = "archive://updated";
const PREVIEW_STRING_LIMIT: usize = 16_384;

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

/// Pure host state. The Codex source path is never used as an index path.
pub struct DesktopBackend {
    pub codex_home: Option<PathBuf>,
    pub db_path: PathBuf,
    pub store: Arc<Mutex<IndexStore>>,
    pub write_lock: Arc<Mutex<()>>,
    pub watcher: Arc<Mutex<Option<ArchiveWatcher>>>,
    pub indexing_in_progress: Arc<AtomicBool>,
    codex_home_state: Arc<Mutex<Option<PathBuf>>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl DesktopBackend {
    pub fn new(codex_home: Option<PathBuf>, db_path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                CoreError::io("create index directory", parent, error).to_string()
            })?;
        }
        let store = IndexStore::open(&db_path, CODEX_PARSER_VERSION).map_err(core_error)?;
        Ok(Self {
            codex_home: codex_home.clone(),
            db_path,
            store: Arc::new(Mutex::new(store)),
            write_lock: Arc::new(Mutex::new(())),
            watcher: Arc::new(Mutex::new(None)),
            indexing_in_progress: Arc::new(AtomicBool::new(false)),
            codex_home_state: Arc::new(Mutex::new(codex_home)),
            last_error: Arc::new(Mutex::new(None)),
        })
    }

    pub fn current_codex_home(&self) -> Option<PathBuf> {
        self.codex_home_state
            .lock()
            .ok()
            .and_then(|home| home.clone())
    }

    pub fn sync_once(&self) -> Result<ArchiveUpdateBatch, String> {
        let home = self
            .current_codex_home()
            .ok_or_else(|| "codex_home is not configured".to_owned())?;
        self.indexing_in_progress.store(true, Ordering::Release);
        let result = {
            let _guard = self.write_lock()?;
            let mut writer =
                IndexStore::open(&self.db_path, CODEX_PARSER_VERSION).map_err(core_error)?;
            sync_codex_home_once(&home, &mut writer).map_err(core_error)
        };
        self.indexing_in_progress.store(false, Ordering::Release);
        if let Err(error) = &result {
            self.set_last_error(error.clone());
        }
        result
    }

    pub fn rebuild_index_sync(&self) -> Result<ArchiveUpdateBatch, String> {
        self.indexing_in_progress.store(true, Ordering::Release);
        let home = self.current_codex_home();
        let result = {
            let _guard = self.write_lock()?;
            let mut writer =
                IndexStore::open(&self.db_path, CODEX_PARSER_VERSION).map_err(core_error)?;
            writer.rebuild_reset().map_err(core_error)?;
            match home {
                Some(home) => sync_codex_home_once(&home, &mut writer).map_err(core_error),
                None => Ok(ArchiveUpdateBatch {
                    added_sessions: 0,
                    updated_session_ids: Vec::new(),
                    new_events: 0,
                    parse_errors: 0,
                    indexing_in_progress: false,
                }),
            }
        };
        self.indexing_in_progress.store(false, Ordering::Release);
        if let Err(error) = &result {
            self.set_last_error(error.clone());
        }
        result
    }

    pub fn app_state(&self) -> Result<AppStateDto, String> {
        let home = self.current_codex_home();
        let display = home.as_deref().map(agent_core::error::safe_path_display);
        let diagnostics = self
            .store_lock()?
            .diagnostics(display.clone(), self.last_error_value())
            .map_err(core_error)?;
        Ok(AppStateDto {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            platform: std::env::consts::OS.to_owned(),
            codex_home_display: display,
            diagnostics,
            indexing_in_progress: self.indexing_in_progress.load(Ordering::Acquire),
        })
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
        let store = self.store_lock()?;
        let total = store
            .count_sessions(query.as_deref(), filter)
            .map_err(core_error)?;
        let sessions = store
            .list_sessions(query.as_deref(), filter, page_limit, offset)
            .map_err(core_error)?;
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
        let limit = limit.unwrap_or(120).min(500);
        let page = self
            .store_lock()?
            .get_session_detail(session_id, offset, limit)
            .map_err(core_error)?
            .ok_or_else(|| "session not found".to_owned())?;
        redact_detail_preview(page)
    }

    pub fn event_raw(&self, session_id: &str, event_id: &str) -> Result<Value, String> {
        let store = self.store_lock()?;
        if !store
            .event_belongs_to_session(session_id, event_id)
            .map_err(core_error)?
        {
            return Err("event not found".to_owned());
        }
        let raw = store
            .get_event_raw(event_id)
            .map_err(core_error)?
            .ok_or_else(|| "event not found".to_owned())?;
        drop(store);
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
        let hits = self
            .store_lock()?
            .search_events(query, None, home.as_deref(), 200)
            .map_err(core_error)?;
        let total = hits.len() as u64;
        let start = usize::try_from(offset).map_err(|_| "cursor is too large".to_owned())?;
        let page = hits
            .into_iter()
            .skip(start)
            .take(page_limit as usize)
            .collect::<Vec<_>>();
        let next_cursor = if offset.saturating_add(page.len() as u64) < total {
            Some((offset + page.len() as u64).to_string())
        } else {
            None
        };
        Ok(SearchSessionsResult {
            hits: page,
            total,
            next_cursor,
        })
    }

    pub fn stats_overview(&self) -> Result<StatsOverview, String> {
        let store = self.store_lock()?;
        store.compute_stats_overview().map_err(core_error)
    }

    pub fn preview_export_for(
        &self,
        session_id: &str,
        format: ExportFormat,
    ) -> Result<ExportPreview, String> {
        let first_page = self
            .store_lock()?
            .get_session_detail(session_id, 0, 500)
            .map_err(core_error)?
            .ok_or_else(|| "session not found".to_owned())?;
        let mut combined_events = first_page.events;
        let total = first_page.total_events;
        let mut offset = combined_events.len() as u64;
        while offset < total {
            let next_page = self
                .store_lock()?
                .get_session_detail(session_id, offset, 500)
                .map_err(core_error)?
                .ok_or_else(|| "session not found".to_owned())?;
            if next_page.events.is_empty() {
                break;
            }
            offset = offset.saturating_add(next_page.events.len() as u64);
            combined_events.extend(next_page.events);
        }
        let full_page = SessionDetailPage {
            summary: first_page.summary,
            events: combined_events,
            total_events: total,
            offset: 0,
            has_more: false,
            subagents: first_page.subagents,
        };
        let redactor = Redactor::shared().map_err(core_error)?;
        let redacted = redact_detail(full_page)?;
        build_export_preview(&redacted, format, redactor).map_err(core_error)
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
        let preview = self.preview_export_for(session_id, format)?;
        write_export_file(destination, &preview, self.current_codex_home().as_deref())
            .map_err(core_error)
    }

    pub fn set_codex_home(&self, path: PathBuf) -> Result<(), String> {
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            CoreError::io("inspect selected codex_home", &path, error).to_string()
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err("selected codex_home is not a directory".to_owned());
        }
        let mut home = self
            .codex_home_state
            .lock()
            .map_err(|_| "codex_home lock poisoned".to_owned())?;
        *home = Some(path);
        Ok(())
    }

    fn store_lock(&self) -> Result<MutexGuard<'_, IndexStore>, String> {
        self.store
            .lock()
            .map_err(|_| "index store lock poisoned".to_owned())
    }

    fn write_lock(&self) -> Result<MutexGuard<'_, ()>, String> {
        self.write_lock
            .lock()
            .map_err(|_| "index write lock poisoned".to_owned())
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

fn core_error(error: CoreError) -> String {
    error.to_string()
}

fn parse_cursor(cursor: Option<&str>) -> Result<u64, String> {
    cursor
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| "cursor must be a non-negative integer".to_owned())
}

fn redact_detail(mut page: SessionDetailPage) -> Result<SessionDetailPage, String> {
    let redactor = Redactor::shared().map_err(core_error)?;
    page.summary = redactor.redact_summary(&page.summary).0;
    page.events = page
        .events
        .iter()
        .map(|event| redactor.redact_event(event).0)
        .collect();
    page.subagents = page
        .subagents
        .iter()
        .map(|link| redact_subagent(link, redactor))
        .collect();
    Ok(page)
}

fn redact_detail_preview(mut page: SessionDetailPage) -> Result<SessionDetailPage, String> {
    page = redact_detail(page)?;
    for event in &mut page.events {
        cap_json_preview(&mut event.data, PREVIEW_STRING_LIMIT);
        cap_json_preview(&mut event.extensions, PREVIEW_STRING_LIMIT);
    }
    Ok(page)
}

fn cap_json_preview(value: &mut Value, max_chars: usize) {
    match value {
        Value::String(text) => {
            if text.chars().nth(max_chars).is_some() {
                let prefix = text.chars().take(max_chars).collect::<String>();
                let omitted = text.chars().count().saturating_sub(max_chars);
                *text = format!(
                    "{prefix}\n… [truncated {omitted} chars; open Raw JSON for full event]"
                );
            }
        }
        Value::Array(items) => {
            for item in items {
                cap_json_preview(item, max_chars);
            }
        }
        Value::Object(map) => {
            for entry in map.values_mut() {
                cap_json_preview(entry, max_chars);
            }
        }
        _ => {}
    }
}

fn redact_subagent(link: &SubagentLink, redactor: &Redactor) -> SubagentLink {
    let session_id = redactor.redact_envelope_id(&link.session_id).0;
    let parent_session_id = redactor.redact_envelope_id(&link.parent_session_id).0;
    let spawn_event_id = link
        .spawn_event_id
        .as_deref()
        .map(|id| redactor.redact_envelope_id(id).0);
    let title = link
        .title
        .as_deref()
        .map(|value| redactor.redact_str(value).0);
    SubagentLink {
        session_id,
        parent_session_id,
        spawn_event_id,
        title,
        status: link.status,
    }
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
    let previous = state
        .watcher
        .lock()
        .map_err(|_| "watcher lock poisoned".to_owned())?
        .take();
    if let Some(previous) = previous {
        previous.shutdown().await.map_err(core_error)?;
    }

    let db_path = state.db_path.clone();
    let write_lock = Arc::clone(&state.write_lock);
    let progress = Arc::clone(&state.indexing_in_progress);
    let home_present = state.current_codex_home().is_some();
    progress.store(home_present, Ordering::Release);

    let reset_res = tokio::task::spawn_blocking(move || {
        let _guard = write_lock
            .lock()
            .map_err(|_| "index write lock poisoned".to_owned())?;
        let mut writer = IndexStore::open(&db_path, CODEX_PARSER_VERSION).map_err(core_error)?;
        writer.rebuild_reset().map_err(core_error)
    })
    .await
    .map_err(|error| format!("rebuild task failed: {error}"))?;

    if let Err(error) = reset_res {
        progress.store(false, Ordering::Release);
        state.set_last_error(error.clone());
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
        start_archive_watcher(app, Arc::clone(&*state)).await?;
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
    let Some(home) = backend.current_codex_home() else {
        backend.indexing_in_progress.store(false, Ordering::Release);
        return Ok(());
    };
    backend.indexing_in_progress.store(true, Ordering::Release);
    let (watcher, mut updates) =
        ArchiveWatcher::start(home, backend.db_path.clone(), WatcherConfig::default())
            .await
            .map_err(|error| {
                backend.indexing_in_progress.store(false, Ordering::Release);
                core_error(error)
            })?;
    let mut slot = backend
        .watcher
        .lock()
        .map_err(|_| "watcher lock poisoned".to_owned())?;
    *slot = Some(watcher);
    drop(slot);
    let backend_events = Arc::clone(&backend);
    tokio::spawn(async move {
        while let Some(batch) = updates.recv().await {
            backend_events
                .indexing_in_progress
                .store(batch.indexing_in_progress, Ordering::Release);
            emit_archive_update(&app, &batch);
        }
    });
    Ok(())
}

pub async fn restart_archive_watcher<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    backend: Arc<DesktopBackend>,
) -> Result<(), String> {
    let previous = backend
        .watcher
        .lock()
        .map_err(|_| "watcher lock poisoned".to_owned())?
        .take();
    if let Some(previous) = previous {
        previous.shutdown().await.map_err(core_error)?;
    }
    start_archive_watcher(app, backend).await
}

pub fn shutdown_archive_watcher(backend: &DesktopBackend) {
    if let Ok(mut slot) = backend.watcher.lock() {
        if let Some(watcher) = slot.take() {
            let _ = watcher.shutdown_blocking();
        }
    }
}
