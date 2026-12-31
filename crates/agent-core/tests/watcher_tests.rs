use agent_core::index::IndexStore;
use agent_core::model::ArchiveUpdateBatch;
use agent_core::parser::{parse_rollout_incremental_with_session, CODEX_PARSER_VERSION};
use agent_core::watcher::{sync_codex_home_once, ArchiveWatcher, WatcherConfig};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::{Duration, Instant, SystemTime};
use tempfile::TempDir;

fn make_home() -> TempDir {
    let temp = TempDir::new().expect("temp dir");
    fs::create_dir_all(temp.path().join("sessions/2026/12/31")).expect("sessions");
    temp
}

fn session_line() -> &'static [u8] {
    br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:00Z","payload":{"id":"session-watch-001","cwd":"/<USER_HOME>/demo"}}
"#
}

fn token_line() -> &'static [u8] {
    br#"{"type":"event_msg","timestamp":"2026-12-31T01:00:01Z","payload":{"type":"token_count","status":"streaming","info":{"last_token_usage":{"input_tokens":5,"output_tokens":3,"total_tokens":8}}}}
"#
}

fn snapshot_tree(root: &std::path::Path) -> Vec<(String, Vec<u8>, SystemTime)> {
    fn visit(
        root: &std::path::Path,
        current: &std::path::Path,
        output: &mut Vec<(String, Vec<u8>, SystemTime)>,
    ) {
        for entry in fs::read_dir(current).expect("read snapshot directory") {
            let entry = entry.expect("snapshot entry");
            let path = entry.path();
            if path.is_dir() {
                visit(root, &path, output);
            } else {
                let relative = path.strip_prefix(root).expect("snapshot relative");
                let metadata = fs::metadata(&path).expect("snapshot metadata");
                output.push((
                    relative.to_string_lossy().replace('\\', "/"),
                    fs::read(&path).expect("snapshot bytes"),
                    metadata.modified().expect("snapshot mtime"),
                ));
            }
        }
    }
    let mut output = Vec::new();
    visit(root, root, &mut output);
    output.sort_by(|left, right| left.0.cmp(&right.0));
    output
}

fn write_rollout(home: &TempDir, bytes: &[u8]) -> std::path::PathBuf {
    let path = home.path().join("sessions/2026/12/31/rollout-watch.jsonl");
    fs::write(&path, bytes).expect("rollout");
    path
}

fn sync(home: &TempDir, store: &mut IndexStore) -> ArchiveUpdateBatch {
    sync_codex_home_once(home.path(), store).expect("sync")
}

#[test]
fn initial_sync_is_read_only_and_indexes_events() {
    let home = make_home();
    let path = write_rollout(&home, session_line());
    fs::write(
        home.path().join("session_index.jsonl"),
        b"{\"session_id\":\"session-watch-001\",\"title\":\"Hinted watcher title\"}\n",
    )
    .expect("session index");
    let before_snapshot = snapshot_tree(home.path());
    let before = fs::read(&path).expect("before bytes");
    let before_meta = fs::metadata(&path).expect("before metadata");
    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    let batch = sync(&home, &mut store);
    assert_eq!(batch.added_sessions, 1);
    assert_eq!(batch.new_events, 1);
    let detail = store
        .get_session_detail("session-watch-001", 0, 20)
        .expect("detail")
        .expect("session");
    assert_eq!(detail.total_events, 1);
    assert_eq!(detail.summary.title, "Hinted watcher title");
    assert_eq!(fs::read(&path).expect("after bytes"), before);
    assert_eq!(snapshot_tree(home.path()), before_snapshot);
    let after_meta = fs::metadata(&path).expect("after metadata");
    assert_eq!(after_meta.len(), before_meta.len());
    assert_eq!(
        after_meta.modified().expect("mtime"),
        before_meta.modified().expect("mtime")
    );
}

#[test]
fn incremental_append_buffers_partial_lines_and_merges_tokens() {
    let home = make_home();
    let path = write_rollout(&home, session_line());
    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    sync(&home, &mut store);
    let original_len = fs::metadata(&path).expect("metadata").len();
    let full_token = token_line();
    let split = full_token.len() - 2;
    let mut file = OpenOptions::new().append(true).open(&path).expect("append");
    file.write_all(&full_token[..split]).expect("partial");
    drop(file);
    let partial = sync(&home, &mut store);
    assert_eq!(partial.new_events, 0);
    let detail = store
        .get_session_detail("session-watch-001", 0, 20)
        .expect("detail")
        .expect("session");
    assert_eq!(detail.total_events, 1);
    let mut file = OpenOptions::new().append(true).open(&path).expect("append");
    file.write_all(&full_token[split..]).expect("complete");
    drop(file);
    let started = Instant::now();
    let report = parse_rollout_incremental_with_session(
        &path,
        "sessions/2026/12/31/rollout-watch.jsonl",
        Some("session-watch-001"),
        original_len,
        1,
        1,
    )
    .expect("incremental parse");
    assert!(
        started.elapsed() < Duration::from_millis(10),
        "incremental wake exceeded 10ms"
    );
    assert_eq!(report.events.len(), 1);
    let completed = sync(&home, &mut store);
    assert_eq!(completed.new_events, 1);
    let detail = store
        .get_session_detail("session-watch-001", 0, 20)
        .expect("detail")
        .expect("session");
    assert_eq!(detail.total_events, 2);
    assert_eq!(detail.summary.token_total, Some(8));
    let report = agent_core::discovery::discover_sources(home.path()).expect("discover");
    let artifact = &report.rollouts[0];
    let state = store
        .get_file_state(&format!("path:{}", artifact.relative_path))
        .expect("state")
        .expect("file state");
    assert_eq!(state.byte_offset, original_len + full_token.len() as u64);
    let hits = store
        .search_events("event", Some("session-watch-001"), Some(home.path()), 20)
        .expect("fts");
    assert!(!hits.is_empty());
}

#[test]
fn truncation_replaces_stale_events() {
    let home = make_home();
    let path = write_rollout(&home, &[session_line(), token_line()].concat());
    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    sync(&home, &mut store);
    fs::write(&path, session_line()).expect("rotate");
    let batch = sync(&home, &mut store);
    assert_eq!(batch.new_events, 1);
    let detail = store
        .get_session_detail("session-watch-001", 0, 20)
        .expect("detail")
        .expect("session");
    assert_eq!(detail.total_events, 1);
    assert_eq!(detail.events.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_watcher_delivers_append_and_shuts_down() {
    let home = make_home();
    let db_dir = TempDir::new().expect("db dir");
    let path = write_rollout(&home, session_line());
    let db = db_dir.path().join("index.sqlite");
    let config = WatcherConfig {
        debounce: Duration::from_millis(50),
        channel_capacity: 16,
        poll_fallback: Duration::from_secs(5),
    };
    let (watcher, mut updates) = ArchiveWatcher::start(home.path().to_path_buf(), db, config)
        .await
        .expect("start");
    let initial = tokio::time::timeout(Duration::from_secs(2), updates.recv())
        .await
        .expect("initial timeout")
        .expect("initial batch");
    assert!(!initial.indexing_in_progress);
    let mut file = OpenOptions::new().append(true).open(&path).expect("append");
    file.write_all(token_line()).expect("append line");
    drop(file);
    let update = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Some(batch) = updates.recv().await {
                if batch.new_events > 0 {
                    break Some(batch);
                }
            } else {
                break None;
            }
        }
    })
    .await
    .expect("update timeout")
    .expect("update batch");
    assert!(update.new_events > 0);
    assert!(!home.path().join("index.sqlite").exists());
    watcher.shutdown().await.expect("shutdown");
}

#[test]
fn chunked_large_sync_and_append_match_full_state() {
    let home = make_home();
    let mut initial = String::from(
        "{\"type\":\"session_meta\",\"timestamp\":\"2026-12-31T01:00:00Z\",\"payload\":{\"id\":\"session-large-chunked\",\"cwd\":\"/<USER_HOME>/demo\",\"model\":\"gpt-test\"}}\n",
    );
    for i in 0..2_500 {
        if i == 10 {
            initial.push_str("{bad json line\n");
        } else if i % 500 == 0 {
            initial.push_str("{\"type\":\"event_msg\",\"timestamp\":\"2026-12-31T01:00:01Z\",\"payload\":{\"type\":\"token_count\",\"status\":\"streaming\",\"info\":{\"last_token_usage\":{\"input_tokens\":4,\"output_tokens\":2,\"total_tokens\":6}}}}\n");
        } else if i == 42 {
            initial.push_str("{\"type\":\"response_item\",\"timestamp\":\"2026-12-31T01:00:01Z\",\"payload\":{\"type\":\"agent_message\",\"child_session_id\":\"child-chunked\",\"parent_session_id\":\"session-large-chunked\",\"message\":\"spawned\"}}\n");
        } else {
            initial.push_str(&format!(
                "{{\"type\":\"response_item\",\"timestamp\":\"2026-12-31T01:00:02Z\",\"payload\":{{\"type\":\"function_call\",\"call_id\":\"c-{i}\",\"name\":\"shell\",\"arguments\":\"{{\\\"command\\\":\\\"echo {i}\\\"}}\"}}}}\n"
            ));
        }
    }
    let path = write_rollout(&home, initial.as_bytes());
    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    let first = sync(&home, &mut store);
    assert_eq!(first.added_sessions, 1);
    assert_eq!(first.new_events, 2_501);
    assert_eq!(first.parse_errors, 1);

    let mut append = String::new();
    for i in 2_500..3_700 {
        if i == 3_000 {
            append.push_str("{\"type\":\"event_msg\",\"timestamp\":\"2026-12-31T01:01:00Z\",\"payload\":{\"type\":\"token_count\",\"status\":\"completed\",\"info\":{\"last_token_usage\":{\"input_tokens\":6,\"output_tokens\":4,\"total_tokens\":10}}}}\n");
        } else {
            append.push_str(&format!(
                "{{\"type\":\"response_item\",\"timestamp\":\"2026-12-31T01:01:01Z\",\"payload\":{{\"type\":\"function_call\",\"call_id\":\"c-{i}\",\"name\":\"apply_patch\",\"arguments\":\"{{\\\"patch\\\":\\\"{i}\\\"}}\"}}}}\n"
            ));
        }
    }
    let mut file = OpenOptions::new().append(true).open(&path).expect("append");
    file.write_all(append.as_bytes()).expect("write append");
    drop(file);

    let second = sync(&home, &mut store);
    assert_eq!(second.added_sessions, 0);
    assert_eq!(second.new_events, 1_200);

    let detail = store
        .get_session_detail("session-large-chunked", 3_690, 20)
        .expect("detail")
        .expect("session exists");
    assert_eq!(detail.total_events, 3_701);
    assert_eq!(detail.summary.event_count, 3_701);
    assert_eq!(detail.summary.token_total, Some(40));
    assert_eq!(detail.subagents.len(), 1);
    assert_eq!(detail.subagents[0].session_id, "child-chunked");

    let stats = store.compute_stats_overview().expect("sql stats");
    assert_eq!(stats.total_sessions, 1);
    assert_eq!(stats.total_events, 3_701);
    assert_eq!(stats.total_errors, 1);
    assert_eq!(stats.token_total, Some(40));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archive_watcher_start_is_nonblocking_and_streams_batches_until_done() {
    let home = make_home();
    let db_dir = TempDir::new().expect("db dir");
    for idx in 0..12_usize {
        let dir = home
            .path()
            .join(format!("sessions/2026/05/{:02}", (idx % 20) + 1));
        fs::create_dir_all(&dir).expect("session dir");
        let file = dir.join(format!("rollout-{idx:02}.jsonl"));
        let content = format!(
            "{{\"type\":\"session_meta\",\"timestamp\":\"2026-05-{:02}T01:00:00Z\",\"payload\":{{\"id\":\"stream-sess-{idx:02}\",\"cwd\":\"/<USER_HOME>/demo\"}}}}\n{{\"type\":\"response_item\",\"timestamp\":\"2026-05-{:02}T01:00:01Z\",\"payload\":{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"item {idx}\"}}]}}}}\n",
            (idx % 20) + 1,
            (idx % 20) + 1
        );
        fs::write(&file, content.as_bytes()).expect("write rollout");
    }

    let db = db_dir.path().join("index.sqlite");
    let start = Instant::now();
    let (watcher, mut updates) = ArchiveWatcher::start(
        home.path().to_path_buf(),
        db.clone(),
        WatcherConfig::default(),
    )
    .await
    .expect("start watcher nonblocking");
    assert!(
        start.elapsed() < Duration::from_millis(250),
        "ArchiveWatcher::start must return quickly without blocking on initial scan"
    );

    let mut seen_sessions = 0_u64;
    let mut finished = false;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(Some(batch)) = tokio::time::timeout(Duration::from_secs(2), updates.recv()).await
        {
            seen_sessions += batch.added_sessions;
            if !batch.indexing_in_progress {
                finished = true;
                break;
            }
        } else {
            break;
        }
    }
    assert!(finished, "watcher must deliver completion batch");
    assert_eq!(seen_sessions, 12);

    let store = IndexStore::open(&db, CODEX_PARSER_VERSION).expect("open reader");
    assert_eq!(store.all_session_summaries().expect("summaries").len(), 12);
    watcher.shutdown().await.expect("shutdown");
}
