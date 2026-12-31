use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use tempfile::TempDir;

fn fixture_home() -> (TempDir, PathBuf, PathBuf) {
    let temp = tempfile::tempdir().expect("temporary directory");
    let home = temp.path().join("codex-home");
    let db = temp.path().join("db").join("index.sqlite");
    copy_directory(Path::new("../../fixtures/sanitized/basic"), &home);
    (temp, home, db)
}

fn copy_directory(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("create target");
    for entry in fs::read_dir(source).expect("read fixture") {
        let entry = entry.expect("fixture entry");
        let destination = target.join(entry.file_name());
        if entry.file_type().expect("fixture type").is_dir() {
            copy_directory(&entry.path(), &destination);
        } else {
            fs::copy(entry.path(), destination).expect("copy fixture");
        }
    }
}

fn http_response(address: &str, request: &str) -> String {
    let mut stream = TcpStream::connect(address).expect("connect server");
    stream.write_all(request.as_bytes()).expect("write request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read response");
    response
}

fn command(home: &Path, db: &Path) -> Command {
    let binary = std::env::var("CARGO_BIN_EXE_agent-cli")
        .or_else(|_| std::env::var("CARGO_BIN_EXE_agent_cli"))
        .unwrap_or_else(|_| "target/debug/agent-cli.exe".to_owned());
    let mut command = Command::new(binary);
    command.arg("--codex-home").arg(home).arg("--index").arg(db);
    command
}

#[test]
fn scan_search_stats_doctor_and_rebuild_are_isolated() {
    let (_temp, home, db) = fixture_home();
    let source = home.join("sessions/2026/05/01/rollout-basic.jsonl");
    let before = fs::read(&source).expect("read source");
    let output = command(&home, &db)
        .args(["--json", "scan"])
        .output()
        .expect("scan");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scan: serde_json::Value = serde_json::from_slice(&output.stdout).expect("scan json");
    assert_eq!(scan["sessions"], 1);
    let output = command(&home, &db)
        .args(["--json", "search", "fixture"])
        .output()
        .expect("search");
    assert!(output.status.success());
    assert!(!serde_json::from_slice::<serde_json::Value>(&output.stdout)
        .expect("search json")
        .as_array()
        .expect("hits")
        .is_empty());
    for subcommand in ["stats", "doctor", "rebuild-index"] {
        let output = command(&home, &db)
            .args(["--json", subcommand])
            .output()
            .expect("command");
        assert!(
            output.status.success(),
            "{subcommand}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        if subcommand == "doctor" {
            let doctor: serde_json::Value =
                serde_json::from_slice(&output.stdout).expect("doctor json");
            assert_eq!(doctor["diagnostics"]["source"]["root_found"], true);
            assert_eq!(doctor["diagnostics"]["source"]["sessions_found"], true);
            assert_eq!(doctor["diagnostics"]["source"]["rollout_files"], 1);
        }
    }
    assert_eq!(
        before,
        fs::read(source).expect("read source after commands")
    );
}

#[test]
fn export_requires_confirmation_and_rejects_codex_home() {
    let (_temp, home, db) = fixture_home();
    let inside = home.join("export.json");
    let output = command(&home, &db)
        .args(["export", "session-basic-001", "--format", "json", "--yes"])
        .arg("--out")
        .arg(&inside)
        .output()
        .expect("inside export");
    assert!(!output.status.success());
    assert!(!inside.exists());
    let outside = db.with_file_name("export.json");
    let output = command(&home, &db)
        .args(["export", "session-basic-001", "--format", "json", "--yes"])
        .arg("--out")
        .arg(&outside)
        .output()
        .expect("outside export");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(outside.exists());
}

#[test]
fn serve_exposes_read_only_routes_and_rejects_bad_host() {
    let (temp, home, db) = fixture_home();
    let web_dist = temp.path().join("web-dist");
    fs::create_dir_all(web_dist.join("assets")).expect("create web dist");
    fs::write(
        web_dist.join("index.html"),
        "<!doctype html><html><head></head><body>ok</body></html>",
    )
    .expect("write index.html");
    fs::write(web_dist.join("assets/app.js"), "console.log('ok');").expect("write app.js");
    fs::write(web_dist.join("assets/app.css"), "body{margin:0;}").expect("write app.css");

    let mut child = command(&home, &db)
        .args(["serve", "--port", "0", "--web-dist"])
        .arg(&web_dist)
        .stdout(Stdio::piped())
        .spawn()
        .expect("serve");
    let mut line = String::new();
    let stdout = child.stdout.as_mut().expect("serve stdout");
    let start = std::time::Instant::now();
    while !line.contains('\n') && start.elapsed() < Duration::from_secs(5) {
        let mut byte = [0_u8; 1];
        if stdout.read(&mut byte).expect("read server address") == 0 {
            break;
        }
        line.push(char::from(byte[0]));
    }
    assert!(
        !line.trim().is_empty(),
        "server produced no address: {line:?}"
    );
    let address = line
        .trim()
        .strip_prefix("http://")
        .unwrap_or_else(|| panic!("server address: {line:?}"));
    let response = http_response(
        address,
        &format!("GET /api/state HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(response.starts_with("HTTP/1.1 200"));
    for path in [
        "/api/diagnostics",
        "/api/sessions",
        "/api/search?query=fixture",
        "/api/stats",
    ] {
        let response = http_response(
            address,
            &format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
        );
        assert!(response.starts_with("HTTP/1.1 200"), "{path}: {response}");
    }
    let diagnostics = http_response(
        address,
        &format!("GET /api/diagnostics HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(diagnostics.contains("\"root_found\":true"));
    assert!(diagnostics.contains("\"origin\":\"explicit\""));
    let html = http_response(
        address,
        &format!("GET / HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(html.contains("window.__ASV_LOCAL_WEB__=true"));
    let js = http_response(
        address,
        &format!("GET /assets/app.js HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(js.contains("Content-Type: text/javascript; charset=utf-8"));
    let css = http_response(
        address,
        &format!("GET /assets/app.css HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(css.contains("Content-Type: text/css; charset=utf-8"));
    let traversal = http_response(
        address,
        &format!("GET /../secret.txt HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(traversal.starts_with("HTTP/1.1 403"));
    let preview_body = r#"{"session_id":"session-basic-001","format":"json","confirmed":false}"#;
    let preview = http_response(
        address,
        &format!("POST /api/export/preview HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{preview_body}", preview_body.len()),
    );
    assert!(preview.starts_with("HTTP/1.1 200"));
    let forbidden = http_response(
        address,
        "GET /api/state HTTP/1.1\r\nHost: evil.example\r\nConnection: close\r\n\r\n",
    );
    assert!(forbidden.starts_with("HTTP/1.1 403"));
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn serve_redacts_api_payloads_and_enforces_raw_session_ownership() {
    let temp = TempDir::new().expect("temp dir");
    let home = temp.path().join("codex-home");
    let db = temp.path().join("app-data").join("index.sqlite");
    fs::create_dir_all(home.join("sessions/2026/05/01")).expect("sessions dir");

    let secret = format!("{}CliSecret001", concat!("sk-", "live"));
    let rollout_a = format!(
        "{{\"type\":\"session_meta\",\"timestamp\":\"2026-05-01T09:00:00Z\",\"payload\":{{\"id\":\"sess-alpha\",\"cwd\":\"/tmp/a\",\"title\":\"Contact dev@example.com with {secret}\"}}}}\n{{\"type\":\"response_item\",\"timestamp\":\"2026-05-01T09:00:01Z\",\"payload\":{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"hello {secret}\"}}]}}}}\n"
    );
    let rollout_b = "{\"type\":\"session_meta\",\"timestamp\":\"2026-05-01T09:01:00Z\",\"payload\":{\"id\":\"sess-beta\",\"cwd\":\"/tmp/b\"}}\n";
    fs::write(
        home.join("sessions/2026/05/01/rollout-alpha.jsonl"),
        rollout_a.as_bytes(),
    )
    .expect("write rollout a");
    fs::write(
        home.join("sessions/2026/05/01/rollout-beta.jsonl"),
        rollout_b.as_bytes(),
    )
    .expect("write rollout b");

    let inside_index = home.join("nested").join("index.sqlite");
    let rejected = command(&home, &inside_index)
        .args(["scan"])
        .output()
        .expect("scan inside");
    assert!(!rejected.status.success());
    assert!(!home.join("nested").exists());

    let web_dist = temp.path().join("web-dist");
    fs::create_dir_all(&web_dist).expect("web dist");
    fs::write(web_dist.join("index.html"), "<!doctype html><html></html>").expect("index.html");

    let mut child = command(&home, &db)
        .args(["serve", "--port", "0", "--web-dist"])
        .arg(&web_dist)
        .stdout(Stdio::piped())
        .spawn()
        .expect("serve");
    let mut line = String::new();
    let stdout = child.stdout.as_mut().expect("serve stdout");
    let start = std::time::Instant::now();
    while !line.contains('\n') && start.elapsed() < Duration::from_secs(5) {
        let mut byte = [0_u8; 1];
        if stdout.read(&mut byte).expect("read server address") == 0 {
            break;
        }
        line.push(char::from(byte[0]));
    }
    let address = line.trim().strip_prefix("http://").expect("http address");

    let list_res = http_response(
        address,
        &format!("GET /api/sessions HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(list_res.starts_with("HTTP/1.1 200"));
    assert!(!list_res.contains(&secret));
    assert!(!list_res.contains("dev@example.com"));

    let detail_res = http_response(
        address,
        &format!(
            "GET /api/sessions/sess-alpha HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
        ),
    );
    assert!(detail_res.starts_with("HTTP/1.1 200"));
    assert!(!detail_res.contains(&secret));
    let (_, detail_body) = detail_res.split_once("\r\n\r\n").expect("http body");
    let detail_json: serde_json::Value = serde_json::from_str(detail_body).expect("detail json");
    let event_id = detail_json["events"][1]["id"].as_str().expect("event id");

    let wrong_session_raw = http_response(
        address,
        &format!("GET /api/sessions/sess-beta/events/{event_id}/raw HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(
        wrong_session_raw.starts_with("HTTP/1.1 404"),
        "{wrong_session_raw}"
    );

    let owner_raw = http_response(
        address,
        &format!("GET /api/sessions/sess-alpha/events/{event_id}/raw HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    );
    assert!(owner_raw.starts_with("HTTP/1.1 200"), "{owner_raw}");
    assert!(!owner_raw.contains(&secret));

    let unpreviewed_dest = temp.path().join("unpreviewed.json");
    let unpreviewed_body = serde_json::json!({
        "session_id": "sess-alpha",
        "format": "json",
        "confirmed": true,
        "destination": unpreviewed_dest,
    })
    .to_string();
    let unpreviewed_res = http_response(
        address,
        &format!(
            "POST /api/export HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{unpreviewed_body}",
            unpreviewed_body.len()
        ),
    );
    assert!(
        unpreviewed_res.starts_with("HTTP/1.1 400"),
        "{unpreviewed_res}"
    );
    assert!(!unpreviewed_dest.exists());

    let preview_body = r#"{"session_id":"sess-alpha","format":"json"}"#;
    let preview_res = http_response(
        address,
        &format!(
            "POST /api/export/preview HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{preview_body}",
            preview_body.len()
        ),
    );
    assert!(preview_res.starts_with("HTTP/1.1 200"), "{preview_res}");

    let export_dest = temp.path().join("previewed.json");
    let export_body = serde_json::json!({
        "session_id": "sess-alpha",
        "format": "json",
        "confirmed": true,
        "destination": export_dest,
    })
    .to_string();
    let export_res = http_response(
        address,
        &format!(
            "POST /api/export HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{export_body}",
            export_body.len()
        ),
    );
    assert!(export_res.starts_with("HTTP/1.1 200"), "{export_res}");
    assert!(export_dest.exists());

    let rebuild_res = http_response(
        address,
        &format!("POST /api/index/rebuild HTTP/1.1\r\nHost: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    );
    assert!(rebuild_res.starts_with("HTTP/1.1 200"), "{rebuild_res}");

    let _ = child.kill();
    let _ = child.wait();
}
