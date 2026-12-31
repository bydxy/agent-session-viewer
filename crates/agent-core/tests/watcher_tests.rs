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

#[test]
fn in_place_overwrite_with_larger_content_replaces_stale_events() {
    let home = make_home();
    let path = write_rollout(&home, session_line());
    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    sync(&home, &mut store);
    assert_eq!(store.all_session_summaries().expect("before").len(), 1);

    let replacement = br#"{"type":"session_meta","timestamp":"2026-12-31T02:00:00Z","payload":{"id":"session-replaced-002","cwd":"/<USER_HOME>/demo"}}
{"type":"response_item","timestamp":"2026-12-31T02:00:01Z","payload":{"type":"message","role":"user","content":[{"type":"text","text":"Rewritten file content much longer than original"}]}}
"#;
    fs::write(&path, replacement).expect("overwrite larger rollout");
    let _batch = sync(&home, &mut store);
    let summaries = store.all_session_summaries().expect("after");
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].id, "session-replaced-002");
    assert_eq!(summaries[0].event_count, 2);
}

#[test]
fn in_place_overwrite_with_identical_size_and_mtime_replaces_stale_events() {
    let home = make_home();
    let mut initial = Vec::from(
        br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:00Z","payload":{"id":"session-same-meta","cwd":"/<USER_HOME>/demo"}}
"#,
    );
    for idx in 0..60 {
        initial.extend_from_slice(
            format!(
                "{{\"type\":\"response_item\",\"timestamp\":\"2026-12-31T01:00:01Z\",\"payload\":{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"pad-{idx:03}-012345678901234567890123456789012345678901234567890123456789\"}}]}}}}\n"
            )
            .as_bytes(),
        );
    }
    let tail_prefix = br#"{"type":"response_item","timestamp":"2026-12-31T01:00:02Z","payload":{"type":"message","role":"user","content":[{"type":"text","text":"tail-alpha-001"}]}}
"#;
    let tail_replaced = br#"{"type":"response_item","timestamp":"2026-12-31T01:00:02Z","payload":{"type":"message","role":"user","content":[{"type":"text","text":"tail-omega-999"}]}}
"#;
    assert_eq!(tail_prefix.len(), tail_replaced.len());

    let mut replacement = initial.clone();
    initial.extend_from_slice(tail_prefix);
    replacement.extend_from_slice(tail_replaced);
    assert_eq!(initial.len(), replacement.len());

    let path = write_rollout(&home, &initial);
    let original_mtime = fs::metadata(&path)
        .expect("initial meta")
        .modified()
        .expect("mtime");

    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    sync(&home, &mut store);

    {
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&path)
            .expect("open replacement");
        file.write_all(&replacement).expect("write replacement");
        file.set_modified(original_mtime).expect("restore mtime");
    }

    let before_resync = fs::metadata(&path).expect("rewritten meta");
    assert_eq!(before_resync.len(), initial.len() as u64);

    let batch = sync(&home, &mut store);
    assert_eq!(
        batch.updated_session_ids,
        vec!["session-same-meta".to_string()]
    );
    let detail = store
        .get_session_detail("session-same-meta", 0, 100)
        .expect("detail")
        .expect("session");
    assert_eq!(detail.total_events, 62);
    let serialized = serde_json::to_string(&detail.events).expect("serialize events");
    assert!(serialized.contains("tail-omega-999"));
    assert!(!serialized.contains("tail-alpha-001"));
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

#[test]
fn shutdown_token_cancels_without_active_async_waiters() {
    let token = agent_core::watcher::ShutdownToken::new();
    assert!(!token.is_cancelled());
    token.cancel();
    assert!(token.is_cancelled());
}

#[test]
fn in_place_overwrite_in_middle_with_identical_size_and_mtime_replaces_stale_events() {
    let home = make_home();
    let mut bytes = Vec::from(
        br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:00Z","payload":{"id":"session-mid-001","cwd":"/<USER_HOME>/demo"}}
"#,
    );
    for idx in 0..80 {
        let marker = if idx == 40 {
            "mid-marker-alpha-001"
        } else {
            "mid-marker-steady-00"
        };
        bytes.extend_from_slice(
            format!(
                "{{\"type\":\"response_item\",\"timestamp\":\"2026-12-31T01:00:01Z\",\"payload\":{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"item-{idx:03}-{marker}-012345678901234567890123456789\"}}]}}}}\n"
            )
            .as_bytes(),
        );
    }
    let rewritten = String::from_utf8(bytes.clone())
        .expect("utf8 initial")
        .replacen("mid-marker-alpha-001", "mid-marker-omega-999", 1)
        .into_bytes();
    assert_eq!(bytes.len(), rewritten.len());

    let path = write_rollout(&home, &bytes);
    let original_mtime = fs::metadata(&path)
        .expect("meta")
        .modified()
        .expect("mtime");

    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    sync(&home, &mut store);

    {
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&path)
            .expect("open");
        file.write_all(&rewritten).expect("write");
        file.set_modified(original_mtime).expect("restore mtime");
    }

    let batch = sync(&home, &mut store);
    assert_eq!(
        batch.updated_session_ids,
        vec!["session-mid-001".to_owned()]
    );
    let detail = store
        .get_session_detail("session-mid-001", 0, 120)
        .expect("detail")
        .expect("session");
    let serialized = serde_json::to_string(&detail.events).expect("json");
    assert!(serialized.contains("mid-marker-omega-999"));
    assert!(!serialized.contains("mid-marker-alpha-001"));
}

#[test]
fn appended_region_in_place_overwrite_with_identical_size_and_mtime_replaces_stale_events() {
    let home = make_home();
    let path = write_rollout(&home, session_line());
    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    sync(&home, &mut store);

    let line_alpha = br#"{"type":"response_item","timestamp":"2026-12-31T01:00:02Z","payload":{"type":"message","role":"user","content":[{"type":"text","text":"appended-alpha-111"}]}}
"#;
    let line_omega = br#"{"type":"response_item","timestamp":"2026-12-31T01:00:02Z","payload":{"type":"message","role":"user","content":[{"type":"text","text":"appended-omega-999"}]}}
"#;
    assert_eq!(line_alpha.len(), line_omega.len());

    {
        let mut file = OpenOptions::new().append(true).open(&path).expect("append");
        file.write_all(line_alpha).expect("write alpha");
    }
    sync(&home, &mut store);
    let mtime_after_append = fs::metadata(&path)
        .expect("meta")
        .modified()
        .expect("mtime");

    let mut replaced = session_line().to_vec();
    replaced.extend_from_slice(line_omega);
    {
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&path)
            .expect("rewrite");
        file.write_all(&replaced).expect("write omega");
        file.set_modified(mtime_after_append)
            .expect("restore mtime");
    }

    let batch = sync(&home, &mut store);
    assert_eq!(
        batch.updated_session_ids,
        vec!["session-watch-001".to_owned()]
    );
    let detail = store
        .get_session_detail("session-watch-001", 0, 20)
        .expect("detail")
        .expect("session");
    let serialized = serde_json::to_string(&detail.events).expect("json");
    assert!(serialized.contains("appended-omega-999"));
    assert!(!serialized.contains("appended-alpha-111"));
}

#[test]
fn parent_rewritten_to_zero_subagents_clears_parent_link_while_keeping_child_link() {
    let home = make_home();
    let parent_path = home.path().join("sessions/2026/12/31/rollout-parent.jsonl");
    let child_path = home.path().join("sessions/2026/12/31/rollout-child.jsonl");

    let parent_with_spawn = br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:00Z","payload":{"id":"p-own-1","cwd":"/<USER_HOME>/demo"}}
{"type":"response_item","timestamp":"2026-12-31T01:00:01Z","payload":{"type":"agent_message","child_session_id":"c-own-1","parent_session_id":"p-own-1","message":"spawn"}}
"#;
    let child_with_fallback = br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:02Z","payload":{"id":"c-own-1","parent_session_id":"p-own-1","cwd":"/<USER_HOME>/demo"}}
{"type":"response_item","timestamp":"2026-12-31T01:00:03Z","payload":{"type":"message","role":"user","content":[{"type":"text","text":"child hello"}]}}
"#;
    fs::write(&parent_path, parent_with_spawn).expect("write parent");
    fs::write(&child_path, child_with_fallback).expect("write child");

    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    sync(&home, &mut store);
    let initial = store
        .get_session_detail("p-own-1", 0, 50)
        .expect("detail")
        .expect("parent");
    assert_eq!(initial.subagents.len(), 1);
    assert!(initial.subagents[0].spawn_event_id.is_some());

    // Rewrite parent without any spawn link -> clears parent-owned link, keeps child-owned fallback.
    let parent_no_spawn = br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:00Z","payload":{"id":"p-own-1","cwd":"/<USER_HOME>/demo"}}
{"type":"response_item","timestamp":"2026-12-31T01:00:01Z","payload":{"type":"message","role":"user","content":[{"type":"text","text":"parent standalone"}]}}
"#;
    fs::write(&parent_path, parent_no_spawn).expect("rewrite parent");
    sync(&home, &mut store);
    let after_parent_clear = store
        .get_session_detail("p-own-1", 0, 50)
        .expect("detail")
        .expect("parent");
    assert_eq!(after_parent_clear.subagents.len(), 1);
    assert_eq!(after_parent_clear.subagents[0].session_id, "c-own-1");
    assert!(after_parent_clear.subagents[0].spawn_event_id.is_none());

    // Rewrite child without parent_session_id too -> clears remaining child-owned link.
    let child_no_parent = br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:02Z","payload":{"id":"c-own-1","cwd":"/<USER_HOME>/demo"}}
"#;
    fs::write(&child_path, child_no_parent).expect("rewrite child");
    sync(&home, &mut store);
    let after_both_clear = store
        .get_session_detail("p-own-1", 0, 50)
        .expect("detail")
        .expect("parent");
    assert!(after_both_clear.subagents.is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn current_thread_runtime_shutdown_blocking_joins_worker_cleanly() {
    let home = make_home();
    let db_dir = TempDir::new().expect("db dir");
    write_rollout(&home, session_line());
    let (watcher, _updates) = ArchiveWatcher::start(
        home.path().to_path_buf(),
        db_dir.path().join("index.sqlite"),
        WatcherConfig::default(),
    )
    .await
    .expect("start watcher");
    let started = Instant::now();
    watcher
        .shutdown_blocking()
        .expect("shutdown blocking on current_thread");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn zst_rollout_warm_reopen_keeps_zst_digest_and_skips_reparse() {
    let home = make_home();
    let db_dir = TempDir::new().expect("db dir");
    let db = db_dir.path().join("index.sqlite");
    let raw = format!(
        "{}{}",
        String::from_utf8_lossy(session_line()),
        String::from_utf8_lossy(token_line())
    );
    let compressed = zstd::stream::encode_all(raw.as_bytes(), 3).expect("compress zst");
    let zst_path = home
        .path()
        .join("sessions/2026/12/31/rollout-zst.jsonl.zst");
    fs::write(&zst_path, &compressed).expect("write zst");

    {
        let mut store = IndexStore::open(&db, CODEX_PARSER_VERSION).expect("open store");
        let first = sync_codex_home_once(home.path(), &mut store).expect("first sync");
        assert_eq!(first.added_sessions, 1);
        assert_eq!(first.new_events, 2);
    }

    {
        let mut reopened = IndexStore::open(&db, CODEX_PARSER_VERSION).expect("reopen store");
        let warm = sync_codex_home_once(home.path(), &mut reopened).expect("warm sync");
        assert_eq!(warm.added_sessions, 0);
        assert_eq!(warm.new_events, 0);
        assert!(warm.updated_session_ids.is_empty());
    }
}

#[test]
fn watcher_batch_redacts_sensitive_session_ids() {
    let home = make_home();
    let line = br#"{"type":"session_meta","timestamp":"2026-12-31T01:00:00Z","payload":{"id":"sess-dev@example.com-0123456789abcdef0123456789abcdef","cwd":"/<USER_HOME>/demo"}}
"#;
    write_rollout(&home, line);
    let mut store = IndexStore::open_in_memory(CODEX_PARSER_VERSION).expect("store");
    let batch = sync(&home, &mut store);
    assert_eq!(batch.updated_session_ids.len(), 1);
    assert!(!batch.updated_session_ids[0].contains("dev@example.com"));
    assert!(!batch.updated_session_ids[0].contains("0123456789abcdef0123456789abcdef"));
}

#[test]
fn db_write_actor_run_and_shutdown_preserve_accepted_writes() {
    use agent_core::index::IndexedFileState;
    use agent_core::model::{
        CanonicalEvent, CompatibilityStatus, EventStatus, SessionStatus, SessionSummary,
        SourceLocation,
    };
    use agent_core::watcher::DbWriteActor;
    use serde_json::json;
    use std::sync::{Arc, Barrier, Mutex};
    use std::thread;

    for round in 0..8 {
        let dir = TempDir::new().expect("dir");
        let db_path = dir.path().join("writer-race.sqlite");
        let writer =
            DbWriteActor::open(db_path.clone(), CODEX_PARSER_VERSION.to_owned()).expect("writer");
        let barrier = Arc::new(Barrier::new(3));
        let mut handles = Vec::new();
        let accepted = Arc::new(Mutex::new(Vec::<(String, String)>::new()));

        for worker_idx in 0..2 {
            let w = writer.clone();
            let b = Arc::clone(&barrier);
            let acc = Arc::clone(&accepted);
            handles.push(thread::spawn(move || {
                b.wait();
                for seq in 0..20 {
                    let key = format!("r{round}-w{worker_idx}-s{seq}");
                    let sid = format!("sess-{key}");
                    let ev_id = format!("{sid}:0");
                    let source = format!("sessions/2026/12/31/rollout-{key}.jsonl");
                    let state = IndexedFileState {
                        file_key: key.clone(),
                        relative_path: source.clone(),
                        size_bytes: 128,
                        mtime_ns: 123,
                        byte_offset: 128,
                        last_line: 1,
                        parser_version: CODEX_PARSER_VERSION.to_owned(),
                        status: "complete".to_owned(),
                    };
                    let summary = SessionSummary {
                        id: sid.clone(),
                        title: format!("Writer race {key}"),
                        cwd_display: "<USER_HOME>".to_owned(),
                        model: Some("gpt-test".to_owned()),
                        status: SessionStatus::Completed,
                        started_at: Some("2026-12-31T01:00:00Z".to_owned()),
                        updated_at: Some("2026-12-31T01:00:01Z".to_owned()),
                        event_count: 1,
                        tool_calls: 0,
                        errors: 0,
                        token_total: Some(10),
                        token_input: Some(6),
                        token_output: Some(4),
                        source_file: source.clone(),
                        compatibility: CompatibilityStatus::Supported,
                    };
                    let event = CanonicalEvent {
                        id: ev_id.clone(),
                        session_id: sid.clone(),
                        turn_id: Some("turn-1".to_owned()),
                        ordinal: 0,
                        timestamp: Some("2026-12-31T01:00:00Z".to_owned()),
                        kind: "event_msg".to_owned(),
                        record_type: Some("event_msg".to_owned()),
                        payload_type: Some("message".to_owned()),
                        actor: "assistant".to_owned(),
                        status: EventStatus::Success,
                        tool_name: None,
                        summary: format!("persisted {key}"),
                        source: SourceLocation {
                            file: source,
                            line: 1,
                            byte_offset: 0,
                        },
                        compatibility: CompatibilityStatus::Supported,
                        compatibility_reason: None,
                        data: json!({"text": key}),
                        extensions: json!({}),
                        raw: json!({"type": "event_msg"}),
                    };
                    let term = (ev_id, format!("persisted {key}"));
                    if w.run(move |store| {
                        store.upsert_file_batch(&state, &summary, &[event], &[], &[term])
                    })
                    .is_ok()
                    {
                        acc.lock().expect("accepted lock").push((key, sid));
                    }
                }
            }));
        }

        barrier.wait();
        // Ensure at least one concurrent write races into or completes alongside shutdown.
        let wait_deadline = Instant::now() + Duration::from_secs(2);
        while accepted.lock().expect("accepted lock").is_empty() && Instant::now() < wait_deadline {
            thread::sleep(Duration::from_millis(1));
        }
        writer.shutdown();
        for h in handles {
            h.join().expect("worker join");
        }
        let persisted = accepted.lock().expect("accepted lock").clone();
        assert!(
            !persisted.is_empty(),
            "round {round} must persist at least one write before shutdown"
        );
        let post_shutdown = writer.run(|store| store.get_file_state("after-shutdown"));
        assert!(
            post_shutdown.is_err(),
            "writes after shutdown must fail cleanly"
        );
        drop(writer);

        let reopened =
            IndexStore::open_read_only(&db_path, CODEX_PARSER_VERSION).expect("reopen read-only");
        assert_eq!(
            reopened.count_sessions(None, None).expect("count"),
            persisted.len() as u64,
            "every accepted write must be durable in reopened SQLite"
        );
        for (key, sid) in &persisted {
            assert!(
                reopened.get_file_state(key).expect("file state").is_some(),
                "missing file_state for accepted key {key}"
            );
            assert!(
                reopened
                    .get_session_detail(sid, 0, 1)
                    .expect("session detail")
                    .is_some(),
                "missing session for accepted id {sid}"
            );
        }
    }
}

#[test]
fn multi_chunk_truncated_zstd_archive_rolls_back_zero_rows() {
    let home = make_home();
    let db_dir = TempDir::new().expect("db dir");
    let db = db_dir.path().join("index.sqlite");

    // Two concatenated zstd frames: frame 1 exceeds WATCH_CHUNK_SIZE (2,000) so naive single-pass
    // streaming commits chunk 1 before decoding fails in truncated frame 2.
    let mut frame1_raw = String::from(
        "{\"type\":\"session_meta\",\"timestamp\":\"2026-12-31T01:00:00Z\",\"payload\":{\"id\":\"sess-multi-zst-trunc\",\"cwd\":\"/<USER_HOME>/demo\"}}\n",
    );
    for idx in 1..=2_100_u64 {
        frame1_raw.push_str(&format!(
            "{{\"type\":\"response_item\",\"timestamp\":\"2026-12-31T01:00:01Z\",\"payload\":{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"evt-{idx}\"}}]}}}}\n"
        ));
    }
    let mut frame2_raw = String::new();
    for idx in 2_101..=2_250_u64 {
        frame2_raw.push_str(&format!(
            "{{\"type\":\"response_item\",\"timestamp\":\"2026-12-31T01:00:02Z\",\"payload\":{{\"type\":\"message\",\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"evt-{idx}\"}}]}}}}\n"
        ));
    }
    let mut compressed =
        zstd::stream::encode_all(frame1_raw.as_bytes(), 3).expect("compress frame 1");
    let mut frame2 = zstd::stream::encode_all(frame2_raw.as_bytes(), 3).expect("compress frame 2");
    frame2.truncate(frame2.len().saturating_sub(6));
    compressed.extend_from_slice(&frame2);
    let zst_path = home
        .path()
        .join("sessions/2026/12/31/rollout-multi-trunc.jsonl.zst");
    fs::write(&zst_path, &compressed).expect("write truncated multi-chunk zst");

    let mut store = IndexStore::open(&db, CODEX_PARSER_VERSION).expect("open store");
    let err = sync_codex_home_once(home.path(), &mut store)
        .expect_err("truncated multi-chunk zst archive must error");
    let _ = err;
    assert_eq!(
        store.count_sessions(None, None).expect("count"),
        0,
        "truncated multi-chunk zst archive must not commit partial chunk rows"
    );
    assert!(
        store
            .get_file_state("sessions/2026/12/31/rollout-multi-trunc.jsonl.zst")
            .expect("file state")
            .is_none(),
        "truncated multi-chunk zst archive must not persist file_state"
    );
}
