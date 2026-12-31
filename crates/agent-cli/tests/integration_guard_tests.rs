use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use agent_core::index::IndexStore;
use agent_core::parser::CODEX_PARSER_VERSION;
use agent_core::watcher::sync_codex_home_once;
use tempfile::TempDir;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("resolve repository root")
}

fn copy_directory(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("create directory");
    for entry in fs::read_dir(source).expect("read fixture directory") {
        let entry = entry.expect("fixture entry");
        let destination = target.join(entry.file_name());
        if entry.file_type().expect("fixture type").is_dir() {
            copy_directory(&entry.path(), &destination);
        } else {
            fs::copy(entry.path(), destination).expect("copy fixture file");
        }
    }
}

fn snapshot_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read directory") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if entry.file_type().expect("file type").is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .expect("relative path")
                    .to_path_buf();
                let bytes = fs::read(&path).expect("read file bytes");
                out.insert(rel, bytes);
            }
        }
    }
    let mut map = BTreeMap::new();
    walk(root, root, &mut map);
    map
}

fn cli_binary() -> String {
    std::env::var("CARGO_BIN_EXE_agent-cli")
        .or_else(|_| std::env::var("CARGO_BIN_EXE_agent_cli"))
        .unwrap_or_else(|_| {
            repo_root()
                .join("target/debug/agent-cli.exe")
                .display()
                .to_string()
        })
}

#[test]
fn all_sanitized_fixtures_remain_byte_identical_across_cli_commands() {
    let temp = tempfile::tempdir().expect("tempdir");
    let home = temp.path().join("codex-home");
    let index = temp.path().join("isolated-db").join("index.sqlite");
    let export_out = temp.path().join("exports").join("redacted.json");
    fs::create_dir_all(export_out.parent().expect("export parent")).expect("create export dir");

    for suite in [
        "basic",
        "compressed",
        "edge-cases",
        "metadata",
        "redaction",
        "subagents",
    ] {
        copy_directory(&repo_root().join("fixtures/sanitized").join(suite), &home);
    }

    let before = snapshot_tree(&home);
    assert!(before.len() >= 7);

    let bin = cli_binary();
    for args in [
        vec!["--json", "scan"],
        vec!["--json", "search", "fixture"],
        vec!["--json", "stats"],
        vec!["--json", "doctor"],
        vec!["--json", "rebuild-index"],
    ] {
        let output = Command::new(&bin)
            .arg("--codex-home")
            .arg(&home)
            .arg("--index")
            .arg(&index)
            .env("CODEX_HOME", &home)
            .env("HOME", temp.path())
            .env("USERPROFILE", temp.path())
            .args(&args)
            .output()
            .expect("run agent-cli");
        assert!(
            output.status.success(),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let preview_output = Command::new(&bin)
        .arg("--codex-home")
        .arg(&home)
        .arg("--index")
        .arg(&index)
        .args([
            "export",
            "session-redaction-001",
            "--format",
            "json",
            "--yes",
            "--out",
        ])
        .arg(&export_out)
        .output()
        .expect("run export");
    assert!(
        preview_output.status.success(),
        "{}",
        String::from_utf8_lossy(&preview_output.stderr)
    );
    let exported = fs::read_to_string(&export_out).expect("read exported file");
    assert!(!exported.contains("sk-test-redacted-alpha0001"));
    assert!(!exported.contains("test-redacted-jwt-argument"));
    assert!(!exported.contains("test-redacted-password-argument"));
    assert!(!exported.contains("test-redacted-cookie-argument"));
    assert!(!exported.contains("fixture-user-tool"));

    let after = snapshot_tree(&home);
    assert_eq!(before, after, "CODEX_HOME files must remain 100% read-only");
}

#[test]
fn cross_layer_ipc_and_http_contracts_match_frontend() {
    let root = repo_root();
    let tauri_ts =
        fs::read_to_string(root.join("apps/web/src/services/tauri.ts")).expect("tauri.ts");
    let app_tsx = fs::read_to_string(root.join("apps/web/src/App.tsx")).expect("App.tsx");
    let lib_rs =
        fs::read_to_string(root.join("apps/desktop/src-tauri/src/lib.rs")).expect("lib.rs");
    let backend_rs =
        fs::read_to_string(root.join("apps/desktop/src-tauri/src/backend.rs")).expect("backend.rs");
    let http_ts = fs::read_to_string(root.join("apps/web/src/services/http.ts")).expect("http.ts");
    let cli_rs = fs::read_to_string(root.join("crates/agent-cli/src/lib.rs")).expect("cli lib.rs");

    for command in [
        "get_app_state",
        "list_sessions",
        "get_session_detail",
        "get_event_raw",
        "search_sessions",
        "select_codex_home",
        "rebuild_index",
        "preview_export",
        "export_session",
        "get_stats_overview",
        "open_safe_url",
        "open_codex_home",
        "set_ui_scale",
    ] {
        let on_frontend =
            tauri_ts.contains(&format!("'{command}'")) || app_tsx.contains(&format!("'{command}'"));
        assert!(on_frontend, "frontend missing expected IPC call {command}");
        assert!(
            lib_rs.contains(command),
            "lib.rs generate_handler missing {command}"
        );
        assert!(
            backend_rs.contains(&format!("pub async fn {command}"))
                || backend_rs.contains(&format!("pub fn {command}")),
            "backend.rs missing handler {command}"
        );
    }

    for route in [
        "/api/state",
        "/api/diagnostics",
        "/api/sessions",
        "/api/search",
        "/api/stats",
        "/api/index/rebuild",
        "/api/export/preview",
        "/api/export",
        "/api/open-url",
        "/api/codex-home/select",
        "/api/codex-home/open",
        "/api/events",
    ] {
        assert!(http_ts.contains(route), "http.ts missing route {route}");
        assert!(cli_rs.contains(route), "agent-cli missing route {route}");
    }
}

#[test]
fn ten_thousand_event_archive_indexes_and_searches_cleanly() {
    let temp: TempDir = tempfile::tempdir().expect("tempdir");
    let home = temp.path().join("codex-home");
    let out_dir = home.join("sessions/2026/05/03");
    let script = repo_root().join("fixtures/sanitized/generate_stress_fixtures.py");

    let gen = Command::new("python")
        .arg(&script)
        .args(["--count", "10000", "--out-dir"])
        .arg(&out_dir)
        .output()
        .expect("run stress fixture generator");
    assert!(
        gen.status.success(),
        "{}",
        String::from_utf8_lossy(&gen.stderr)
    );
    let before = snapshot_tree(&home);

    let db = temp.path().join("app-data").join("index.sqlite");
    fs::create_dir_all(db.parent().expect("db parent")).expect("create db dir");
    let mut store = IndexStore::open(&db, CODEX_PARSER_VERSION).expect("open stress store");
    let started = std::time::Instant::now();
    let batch = sync_codex_home_once(&home, &mut store).expect("sync 10k events");
    let sync_ms = started.elapsed().as_millis();

    assert_eq!(batch.new_events, 10_000);
    let search_start = std::time::Instant::now();
    let hits = store
        .search_events("alpha", None, Some(&home), 50)
        .expect("search 10k");
    let search_ms = search_start.elapsed().as_millis();
    assert!(!hits.is_empty());

    let detail = store
        .get_session_detail("stress-session-0001", 9_000, 200)
        .expect("detail page")
        .expect("session exists");
    assert_eq!(detail.total_events, 10_000);
    assert_eq!(detail.events.len(), 200);
    assert_eq!(
        snapshot_tree(&home),
        before,
        "stress sync must be read-only"
    );
    eprintln!("[STRESS_10K_DEBUG] sync_ms={sync_ms} search_ms={search_ms}");
}
