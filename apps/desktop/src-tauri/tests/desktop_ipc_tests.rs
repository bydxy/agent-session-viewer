use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use agent_core::model::ExportFormat;
use agent_desktop::backend::{
    ensure_outside_codex_home, is_rect_within_workarea, validate_safe_url, window_min,
    DesktopBackend, WindowRect, WorkArea,
};
use agent_desktop::resolve_data_dir_with;
use tempfile::TempDir;

fn fixture_home() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().expect("temporary fixture directory");
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/sanitized/basic");
    let target = temp.path().join("codex");
    copy_tree(&source, &target);
    (temp, target)
}

fn copy_tree(source: &std::path::Path, target: &std::path::Path) {
    fs::create_dir_all(target).expect("create fixture directory");
    for entry in fs::read_dir(source).expect("read fixture directory") {
        let entry = entry.expect("fixture entry");
        let destination = target.join(entry.file_name());
        if entry.file_type().expect("fixture entry type").is_dir() {
            copy_tree(&entry.path(), &destination);
        } else {
            fs::copy(entry.path(), destination).expect("copy fixture file");
        }
    }
}

fn backend() -> (TempDir, PathBuf, DesktopBackend) {
    let (home_temp, codex_home) = fixture_home();
    let app_data = home_temp.path().join("app-data");
    let db = app_data.join("index.sqlite");
    let backend = DesktopBackend::new(Some(codex_home.clone()), db).expect("open isolated backend");
    backend.sync_once().expect("sync fixture archive");
    (home_temp, codex_home, backend)
}

#[test]
fn desktop_ipc_reads_and_pages_sanitized_archive() {
    let (_temp, _home, backend) = backend();
    let state = backend.app_state().expect("app state");
    assert_eq!(state.platform, std::env::consts::OS);
    assert!(state.diagnostics.index_db_ready);
    assert!(state.diagnostics.source.root_found);
    assert!(state.diagnostics.source.sessions_found);
    assert!(state.diagnostics.source.rollout_files >= 1);

    let first = backend
        .list_sessions(None, None, Some(1), None)
        .expect("first page");
    assert_eq!(first.sessions.len(), 1);
    assert_eq!(first.total, 1);
    assert!(first.next_cursor.is_none());
    let filtered = backend
        .list_sessions(
            None,
            Some(agent_core::model::SessionStatus::Completed),
            Some(200),
            None,
        )
        .expect("filtered page");
    assert_eq!(filtered.total, 1);

    let session_id = first.sessions[0].id.clone();
    let detail = backend
        .session_detail(&session_id, Some(0), Some(2))
        .expect("detail");
    assert_eq!(detail.summary.id, session_id);
    assert!(detail.events.len() <= 2);
    let event_id = detail.events[0].id.clone();
    let raw = backend
        .event_raw(&session_id, &event_id)
        .expect("raw event");
    assert!(raw.get("type").is_some());
    let search = backend
        .search_sessions("fixture", Some(20), None)
        .expect("search");
    assert!(!search.hits.is_empty());
    let stats = backend.stats_overview().expect("stats");
    assert_eq!(stats.total_sessions, 1);
    backend.rebuild_index_sync().expect("rebuild index");
    backend.sync_once().expect("sync");
}

#[test]
fn export_requires_confirmation_and_stays_outside_codex_home() {
    let (temp, codex_home, backend) = backend();
    let session_id = backend
        .list_sessions(None, None, None, None)
        .expect("sessions")
        .sessions[0]
        .id
        .clone();
    let preview = backend
        .preview_export_for(&session_id, ExportFormat::Json)
        .expect("preview");
    assert!(!preview.content.is_empty());
    let outside = temp.path().join("exports").join("session.json");
    assert!(backend
        .export_to_path(&session_id, ExportFormat::Json, &outside, false)
        .is_err());
    let inside = codex_home.join("blocked.json");
    assert!(backend
        .export_to_path(&session_id, ExportFormat::Json, &inside, true)
        .is_err());
    // Exporting Markdown without first generating Markdown preview must fail ticket verification.
    let outside_md = temp.path().join("exports").join("session.md");
    assert!(backend
        .export_to_path(&session_id, ExportFormat::Markdown, &outside_md, true)
        .is_err());
    fs::create_dir_all(outside.parent().expect("outside export parent"))
        .expect("create export directory");
    backend
        .export_to_path(&session_id, ExportFormat::Json, &outside, true)
        .expect("atomic export");
    assert!(outside.is_file());
    let exported = fs::read_to_string(&outside).expect("read exported json");
    assert!(exported.contains("\"raw\": {"));
}

#[test]
fn safe_url_validation_and_workarea_restore_are_strict() {
    assert!(validate_safe_url("https://github.com/bydxy/agent-session-viewer").is_ok());
    for invalid in [
        "javascript:alert(1)",
        "file:///C:/Windows",
        "cmd://",
        "-bad",
    ] {
        assert!(validate_safe_url(invalid).is_err(), "accepted {invalid}");
    }
    let monitors = [
        WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        WorkArea {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        },
    ];
    assert!(is_rect_within_workarea(
        WindowRect {
            x: 2000,
            y: 100,
            width: 800,
            height: 600
        },
        &monitors
    ));
    assert!(!is_rect_within_workarea(
        WindowRect {
            x: 5000,
            y: 100,
            width: 800,
            height: 600
        },
        &monitors
    ));
    assert!(!is_rect_within_workarea(
        WindowRect {
            x: 0,
            y: 0,
            width: 0,
            height: 100
        },
        &monitors
    ));
}

#[test]
fn window_min_clamps_scale_and_cold_start_handles_missing_home() {
    assert_eq!(window_min(75), (576.0, 416.0));
    assert_eq!(window_min(100), (720.0, 520.0));
    assert_eq!(window_min(160), (1080.0, 780.0));

    let temp = tempfile::tempdir().expect("temporary cold-start directory");
    let backend =
        DesktopBackend::new(None, temp.path().join("index.sqlite")).expect("cold start ok");
    let state = backend.app_state().expect("cold start state");
    assert!(state.codex_home_display.is_none());
    let listed = backend
        .list_sessions(None, None, None, None)
        .expect("empty list");
    assert_eq!(listed.total, 0);
}

#[test]
fn new_opens_db_without_sync_and_reads_do_not_block_on_write_lock() {
    let (temp, codex_home) = fixture_home();
    let db = temp.path().join("app-data").join("index.sqlite");
    let backend = DesktopBackend::new(Some(codex_home.clone()), db.clone()).expect("instant open");

    // Startup must not block synchronously scanning CODEX_HOME.
    let initial = backend
        .list_sessions(None, None, Some(20), None)
        .expect("read succeeds immediately");
    assert_eq!(initial.total, 0);

    // Even while background DbWriteActor is occupied, UI reads on ReadConnPool complete unblocked.
    let (entered_tx, entered_rx) = std::sync::mpsc::sync_channel(1);
    let (release_tx, release_rx) = std::sync::mpsc::sync_channel(1);
    let writer = std::sync::Arc::clone(&backend.writer);
    let blocker = std::thread::spawn(move || {
        writer
            .run(move |_| {
                let _ = entered_tx.send(());
                let _ = release_rx.recv();
                Ok(())
            })
            .expect("writer barrier completed");
    });
    entered_rx.recv().expect("writer thread entered job");
    let state = backend
        .app_state()
        .expect("app state unblocked while writer is busy");
    assert!(state.diagnostics.index_db_ready);
    release_tx.send(()).expect("release writer");
    blocker.join().expect("join blocker");

    backend.sync_once().expect("explicit sync populates db");
    drop(backend);

    // Cold reopen reads already-indexed SQLite immediately.
    let reopened = DesktopBackend::new(Some(codex_home), db).expect("reopen");
    let after = reopened
        .list_sessions(None, None, Some(20), None)
        .expect("read existing index");
    assert_eq!(after.total, 1);
}

#[test]
fn export_rejects_codex_home_switch_and_clears_tickets() {
    let (temp, codex_home_a) = fixture_home();
    let codex_home_b = temp.path().join("codex-home-b");
    std::fs::create_dir_all(codex_home_b.join("sessions")).expect("home b");
    let db = temp.path().join("app-data").join("index.sqlite");
    let backend = DesktopBackend::new(Some(codex_home_a), db).expect("backend");
    backend.sync_once().expect("sync home a");

    let sessions = backend
        .list_sessions(None, None, Some(10), None)
        .expect("list")
        .sessions;
    let sid = &sessions[0].id;
    let _preview = backend
        .preview_export_for(sid, ExportFormat::Markdown)
        .expect("preview on home a");

    backend.set_codex_home(codex_home_b).expect("switch home");
    let stale = backend.export_to_path(
        sid,
        ExportFormat::Markdown,
        &temp.path().join("out.md"),
        true,
    );
    assert!(stale.is_err());
}

#[test]
fn resolve_data_dir_respects_override_and_env_fallbacks() {
    let custom = PathBuf::from("E:/isolated-data");
    let env_with_override = HashMap::from([("ASV_DATA_DIR", custom.clone())]);
    assert_eq!(
        resolve_data_dir_with(
            Some(PathBuf::from("E:/default-tauri")),
            "io.github.bydxy.agent-session-viewer",
            |k| env_with_override.get(k).cloned(),
        ),
        custom
    );

    let tauri_default = PathBuf::from("E:/default-tauri");
    assert_eq!(
        resolve_data_dir_with(
            Some(tauri_default.clone()),
            "io.github.bydxy.agent-session-viewer",
            |_| None,
        ),
        tauri_default
    );

    let appdata_env = HashMap::from([("APPDATA", PathBuf::from("E:/roaming"))]);
    assert_eq!(
        resolve_data_dir_with(None, "io.github.bydxy.agent-session-viewer", |k| {
            appdata_env.get(k).cloned()
        }),
        PathBuf::from("E:/roaming/io.github.bydxy.agent-session-viewer")
    );
}

#[test]
fn database_and_data_dir_cannot_reside_inside_codex_home() {
    let temp = tempfile::tempdir().expect("temp dir");
    let codex_home = temp.path().join("codex-home");
    fs::create_dir_all(codex_home.join("sessions")).expect("sessions");

    let inside_db = codex_home.join("nested").join("index.sqlite");
    assert!(ensure_outside_codex_home(&inside_db, &codex_home).is_err());
    assert!(DesktopBackend::new(Some(codex_home.clone()), inside_db.clone()).is_err());
    assert!(!inside_db.exists());
    assert!(!codex_home.join("nested").exists());

    let sibling_db = temp.path().join("app-data").join("index.sqlite");
    let backend =
        DesktopBackend::new(Some(codex_home.clone()), sibling_db).expect("sibling db succeeds");
    assert!(backend.set_codex_home(temp.path().to_path_buf()).is_err());
}

#[test]
fn desktop_ipc_redacts_list_enforces_event_session_and_pages_search_past_200() {
    let temp = tempfile::tempdir().expect("temp dir");
    let codex_home = temp.path().join("codex-home");
    fs::create_dir_all(codex_home.join("sessions/2026/05/01")).expect("sessions");

    let secret = format!("{}Desk001", concat!("sk-", "live"));
    let mut lines = format!(
        "{{\"type\":\"session_meta\",\"timestamp\":\"2026-05-01T09:00:00Z\",\"payload\":{{\"id\":\"sess-desk-1\",\"cwd\":\"/tmp\",\"title\":\"User dev@example.com {secret}\"}}}}\n"
    );
    for idx in 0..205_usize {
        lines.push_str(&format!(
            "{{\"type\":\"response_item\",\"timestamp\":\"2026-05-01T09:00:01Z\",\"payload\":{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"needle_term_{idx}\"}}]}}}}\n"
        ));
    }
    fs::write(
        codex_home.join("sessions/2026/05/01/rollout-desk.jsonl"),
        lines.as_bytes(),
    )
    .expect("write rollout");

    let db = temp.path().join("app-data").join("index.sqlite");
    let backend = DesktopBackend::new(Some(codex_home), db).expect("backend");
    backend.sync_once().expect("sync");

    let listed = backend
        .list_sessions(None, None, Some(10), None)
        .expect("list");
    assert_eq!(listed.sessions.len(), 1);
    assert!(!listed.sessions[0].title.contains("dev@example.com"));
    assert!(!listed.sessions[0].title.contains(&secret));

    let detail = backend
        .session_detail("sess-desk-1", Some(0), Some(10))
        .expect("detail");
    let event_id = &detail.events[0].id;
    assert!(backend.event_raw("sess-wrong", event_id).is_err());

    let page_one = backend
        .search_sessions("needle_term", Some(50), None)
        .expect("search page 1");
    assert_eq!(page_one.total, 205);
    assert_eq!(page_one.hits.len(), 50);
    assert_eq!(page_one.next_cursor.as_deref(), Some("50"));

    let tail = backend
        .search_sessions("needle_term", Some(50), Some("200".to_owned()))
        .expect("search tail");
    assert_eq!(tail.total, 205);
    assert_eq!(tail.hits.len(), 5);
    assert!(tail.next_cursor.is_none());
}
