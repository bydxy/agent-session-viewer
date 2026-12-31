//! Tauri 2 desktop host for Agent Session Viewer.

pub mod backend;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use backend::{
    export_session, get_app_state, get_event_raw, get_session_detail, get_stats_overview,
    list_sessions, open_codex_home, open_safe_url, preview_export, rebuild_index, search_sessions,
    select_codex_home, set_ui_scale, DesktopBackend,
};
use tauri::{Manager, PhysicalPosition, PhysicalSize, RunEvent, WindowEvent};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct StoredWindowState {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

/// Resolve the application data directory from an explicit override, Tauri's path resolver, or env fallbacks.
pub fn resolve_data_dir_with<F>(
    tauri_dir: Option<PathBuf>,
    identifier: &str,
    mut env_path: F,
) -> PathBuf
where
    F: FnMut(&str) -> Option<PathBuf>,
{
    if let Some(custom) = env_path("ASV_DATA_DIR").filter(|p| !p.as_os_str().is_empty()) {
        return custom;
    }
    if let Some(dir) = tauri_dir {
        return dir;
    }
    if let Some(base) = env_path("APPDATA")
        .or_else(|| env_path("LOCALAPPDATA"))
        .or_else(|| env_path("XDG_DATA_HOME"))
        .filter(|p| !p.as_os_str().is_empty())
    {
        return base.join(identifier);
    }
    if let Some(home) = env_path("HOME").filter(|p| !p.as_os_str().is_empty()) {
        return home.join(".local/share").join(identifier);
    }
    if let Some(profile) = env_path("USERPROFILE").filter(|p| !p.as_os_str().is_empty()) {
        return profile.join("AppData/Roaming").join(identifier);
    }
    env::temp_dir().join(identifier)
}

fn resolve_app_data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let identifier = &app.config().identifier;
    let directory = resolve_data_dir_with(app.path().app_data_dir().ok(), identifier, |key| {
        env::var_os(key).map(PathBuf::from)
    });
    if let Some(codex_home) = backend::resolved_codex_home() {
        backend::ensure_outside_codex_home(&directory, &codex_home)?;
    }
    fs::create_dir_all(&directory)
        .map_err(|error| format!("cannot create app data directory: {error}"))?;
    Ok(directory)
}

fn window_state_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(resolve_app_data_dir(app)?.join("window_state.json"))
}

fn save_window_state(window: &tauri::WebviewWindow, path: &Path) -> Result<(), String> {
    if window.is_minimized().unwrap_or(false) {
        return Ok(());
    }
    let position = window
        .outer_position()
        .map_err(|error| format!("cannot read window position: {error}"))?;
    let size = window
        .outer_size()
        .map_err(|error| format!("cannot read window size: {error}"))?;
    let state = StoredWindowState {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        maximized: window
            .is_maximized()
            .map_err(|error| format!("cannot read maximized state: {error}"))?,
    };
    let content = serde_json::to_vec_pretty(&state)
        .map_err(|error| format!("cannot serialize window state: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, content)
        .map_err(|error| format!("cannot write window state: {error}"))?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot finalize window state: {error}"));
    }
    Ok(())
}

fn restore_window_state(window: &tauri::WebviewWindow, path: &Path) -> Result<(), String> {
    let content = match fs::read(path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("cannot read window state: {error}")),
    };
    let state: StoredWindowState = serde_json::from_slice(&content)
        .map_err(|error| format!("cannot parse window state: {error}"))?;
    let monitors = window
        .available_monitors()
        .map_err(|error| format!("cannot query monitors: {error}"))?;
    let visible = monitors.iter().any(|monitor| {
        let work_area = monitor.work_area();
        let left = i64::from(state.x).max(i64::from(work_area.position.x));
        let top = i64::from(state.y).max(i64::from(work_area.position.y));
        let right = (i64::from(state.x) + i64::from(state.width))
            .min(i64::from(work_area.position.x) + i64::from(work_area.size.width));
        let bottom = (i64::from(state.y) + i64::from(state.height))
            .min(i64::from(work_area.position.y) + i64::from(work_area.size.height));
        left < right && top < bottom
    });
    if !visible || state.width == 0 || state.height == 0 {
        return Ok(());
    }
    window
        .set_position(PhysicalPosition::new(state.x, state.y))
        .map_err(|error| format!("cannot restore window position: {error}"))?;
    window
        .set_size(PhysicalSize::new(state.width, state.height))
        .map_err(|error| format!("cannot restore window size: {error}"))?;
    if state.maximized {
        window
            .maximize()
            .map_err(|error| format!("cannot restore maximized state: {error}"))?;
    }
    Ok(())
}

fn setup_window(app: &tauri::App) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Err("main window was not created".to_owned());
    };
    let state_path = window_state_path(app.handle())?;
    let _ = restore_window_state(&window, &state_path);
    #[cfg(target_os = "windows")]
    {
        let _ = window.set_decorations(false);
    }
    let path_for_events = state_path.clone();
    let event_window = window.clone();
    window.on_window_event(move |event| {
        if matches!(
            event,
            WindowEvent::Resized(_)
                | WindowEvent::Moved(_)
                | WindowEvent::CloseRequested { .. }
                | WindowEvent::Destroyed
        ) {
            let _ = save_window_state(&event_window, &path_for_events);
        }
    });
    Ok(())
}

fn app_data_db_path(app: &tauri::App) -> Result<PathBuf, String> {
    Ok(resolve_app_data_dir(app.handle())?.join("index.sqlite"))
}

/// Start the desktop shell.
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .try_init();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let codex_home = backend::resolved_codex_home();
            let db_path = app_data_db_path(app)?;
            let backend = Arc::new(DesktopBackend::new(codex_home, db_path)?);
            setup_window(app)?;
            app.manage(backend.clone());
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = backend::start_archive_watcher(app_handle, backend).await {
                    tracing::warn!("archive watcher startup failed: {error}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            list_sessions,
            get_session_detail,
            get_event_raw,
            search_sessions,
            select_codex_home,
            rebuild_index,
            preview_export,
            export_session,
            get_stats_overview,
            open_safe_url,
            open_codex_home,
            set_ui_scale
        ]);
    match builder.build(tauri::generate_context!()) {
        Ok(app) => app.run(|app_handle, event| {
            if matches!(event, RunEvent::Exit) {
                if let Some(backend) = app_handle.try_state::<Arc<DesktopBackend>>() {
                    backend::shutdown_archive_watcher(&backend);
                }
            }
        }),
        Err(error) => eprintln!("failed to build desktop host: {error}"),
    }
}
