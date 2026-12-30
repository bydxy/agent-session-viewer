//! Thin Tauri 2 desktop host for Agent Session Viewer.

/// Start the desktop shell.
pub fn run() {
    if let Err(err) = tauri::Builder::default().run(tauri::generate_context!()) {
        eprintln!("failed to launch desktop host: {err}");
    }
}
