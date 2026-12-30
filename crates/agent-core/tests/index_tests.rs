use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use agent_core::index::{IndexStore, IndexedFileState};
use agent_core::model::{
    CanonicalEvent, CompatibilityStatus, EventStatus, SessionStatus, SessionSummary,
    SourceLocation, SubagentLink,
};
use rusqlite::Connection;
use serde_json::json;
use tempfile::TempDir;

fn summary(session_id: &str, source_file: &str, event_count: u64) -> SessionSummary {
    SessionSummary {
        id: session_id.to_owned(),
        title: "Index integration session".to_owned(),
        cwd_display: "<USER_HOME>".to_owned(),
        model: Some("gpt-test".to_owned()),
        status: SessionStatus::Completed,
        started_at: Some("2026-12-31T00:00:00Z".to_owned()),
        updated_at: Some("2026-12-31T00:01:00Z".to_owned()),
        event_count,
        tool_calls: 1,
        errors: 0,
        token_total: Some(100),
        token_input: Some(60),
        token_output: Some(40),
        source_file: source_file.to_owned(),
        compatibility: CompatibilityStatus::Supported,
    }
}

fn event(session_id: &str, id: &str, ordinal: u64, offset: u64, summary: &str) -> CanonicalEvent {
    CanonicalEvent {
        id: id.to_owned(),
        session_id: session_id.to_owned(),
        turn_id: Some("turn-1".to_owned()),
        ordinal,
        timestamp: Some("2026-12-31T00:00:00Z".to_owned()),
        kind: "event_msg".to_owned(),
        record_type: Some("event_msg".to_owned()),
        payload_type: Some("message".to_owned()),
        actor: "assistant".to_owned(),
        status: EventStatus::Success,
        tool_name: Some("shell".to_owned()),
        summary: summary.to_owned(),
        source: SourceLocation {
            file: "sessions/rollout.jsonl".to_owned(),
            line: ordinal + 1,
            byte_offset: offset,
        },
        compatibility: CompatibilityStatus::Supported,
        compatibility_reason: None,
        data: json!({"message": summary}),
        extensions: json!({}),
        raw: json!({"type": "event_msg", "summary": summary}),
    }
}

fn state(file_key: &str, byte_offset: u64, last_line: u64) -> IndexedFileState {
    IndexedFileState {
        file_key: file_key.to_owned(),
        relative_path: "sessions/rollout.jsonl".to_owned(),
        size_bytes: byte_offset,
        mtime_ns: 123,
        byte_offset,
        last_line,
        parser_version: "parser-test-v1".to_owned(),
        status: "complete".to_owned(),
    }
}

fn create_source(home: &Path, count: usize) -> (PathBuf, Vec<u64>) {
    let source = home.join("sessions").join("rollout.jsonl");
    fs::create_dir_all(source.parent().expect("source parent exists")).expect("create source dir");
    let mut file = File::create(&source).expect("create source");
    let mut offsets = Vec::with_capacity(count);
    let mut offset = 0_u64;
    for index in 0..count {
        offsets.push(offset);
        let line = format!(
            "{{\"id\":\"event-{index}\",\"summary\":\"English needle {index} 中文关键词\"}}\n"
        );
        file.write_all(line.as_bytes()).expect("write source line");
        offset += line.len() as u64;
    }
    (source, offsets)
}

#[test]
fn open_creates_versioned_schema_and_wal_pragmas() {
    let temp = TempDir::new().expect("temp dir");
    let db_path = temp.path().join("index.sqlite");
    let store = IndexStore::open(&db_path, "parser-test-v1").expect("open index");
    drop(store);

    let connection = Connection::open(&db_path).expect("open sqlite for inspection");
    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("journal mode");
    assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
    let schema_sql: String = connection
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'events_fts'",
            [],
            |row| row.get(0),
        )
        .expect("fts schema");
    assert!(schema_sql.contains("content=''"));
    assert!(schema_sql.contains("detail='none'"));
    let version: String = connection
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .expect("schema version");
    assert!(!version.is_empty());
}

#[test]
fn batch_indexes_more_than_one_thousand_events_and_supports_paging() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let event_count = 1_001_usize;
    let events: Vec<CanonicalEvent> = (0..event_count)
        .map(|index| {
            event(
                "session-1",
                &format!("event-{index}"),
                index as u64,
                index as u64,
                "bulk event",
            )
        })
        .collect();
    let terms: Vec<(String, String)> = events
        .iter()
        .map(|item| (item.id.clone(), "bulk event".to_owned()))
        .collect();
    let file_state = state("file-1", event_count as u64, event_count as u64);
    let summary = summary("session-1", "sessions/rollout.jsonl", event_count as u64);
    store
        .upsert_file_batch(&file_state.clone(), &summary, &events, &[], &terms)
        .expect("batch insert");

    let listed = store
        .list_sessions(None, None, 200, 0)
        .expect("list sessions");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].event_count, event_count as u64);

    let detail = store
        .get_session_detail("session-1", 997, 20)
        .expect("session detail")
        .expect("session exists");
    assert_eq!(detail.events.len(), 4);
    assert_eq!(detail.total_events, event_count as u64);
    assert!(!detail.has_more);
    assert_eq!(detail.events[0].source.file, "sessions/rollout.jsonl");
    assert!(detail.events[0].raw.is_null());

    assert_eq!(
        store
            .get_file_state("file-1")
            .expect("file state")
            .expect("state")
            .byte_offset,
        event_count as u64
    );
}

#[test]
fn fts_search_supports_english_chinese_and_read_only_seek_snippets() {
    let temp = TempDir::new().expect("temp dir");
    let (_source, offsets) = create_source(temp.path(), 4);
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let events: Vec<CanonicalEvent> = offsets
        .iter()
        .enumerate()
        .map(|(index, offset)| {
            event(
                "session-search",
                &format!("search-event-{index}"),
                index as u64,
                *offset,
                if index == 0 {
                    "English needle 中文关键词"
                } else {
                    "ordinary"
                },
            )
        })
        .collect();
    let terms = vec![
        (
            events[0].id.clone(),
            "English needle 中文 关键词".to_owned(),
        ),
        (events[1].id.clone(), "ordinary".to_owned()),
        (events[2].id.clone(), "ordinary".to_owned()),
        (events[3].id.clone(), "ordinary".to_owned()),
    ];
    store
        .upsert_file_batch(
            &state("file-search", 100, 4),
            &summary("session-search", "sessions/rollout.jsonl", 4),
            &events,
            &[],
            &terms,
        )
        .expect("insert search events");

    let english = store
        .search_events("English", Some("session-search"), Some(temp.path()), 20)
        .expect("english search");
    assert_eq!(english.len(), 1);
    assert!(english[0].snippet.contains("English needle"));

    let chinese = store
        .search_events("中文", Some("session-search"), Some(temp.path()), 20)
        .expect("chinese search");
    assert_eq!(chinese.len(), 1);
    assert!(chinese[0].snippet.contains("中文关键词"));
    assert_eq!(chinese[0].source.byte_offset, offsets[0]);

    let filtered = store
        .search_events("ordinary", Some("other-session"), Some(temp.path()), 20)
        .expect("filtered search");
    assert!(filtered.is_empty());
}

#[test]
fn raw_payload_is_lazy_and_file_state_resumes_incremental_offsets() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let first = event("session-raw", "raw-event", 0, 0, "raw lookup");
    store
        .upsert_file_batch(
            &state("file-raw", 20, 1),
            &summary("session-raw", "sessions/rollout.jsonl", 1),
            &[first],
            &[],
            &[("raw-event".to_owned(), "raw lookup".to_owned())],
        )
        .expect("insert raw event");
    let raw = store
        .get_event_raw("raw-event")
        .expect("raw lookup")
        .expect("raw payload exists");
    assert_eq!(raw["type"], json!("event_msg"));
    assert_eq!(
        store
            .get_file_state("file-raw")
            .expect("file state")
            .expect("state")
            .last_line,
        1
    );

    store
        .upsert_file_batch(
            &state("file-raw", 42, 2),
            &summary("session-raw", "sessions/rollout.jsonl", 1),
            &[],
            &[],
            &[],
        )
        .expect("update file state");
    let resumed = store
        .get_file_state("file-raw")
        .expect("resumed state")
        .expect("state exists");
    assert_eq!(resumed.byte_offset, 42);
    assert_eq!(resumed.last_line, 2);
}

#[test]
fn rebuild_reset_removes_index_and_allows_identical_rebuild() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let events = vec![event(
        "session-rebuild",
        "rebuild-event",
        0,
        0,
        "rebuild marker",
    )];
    let links = vec![SubagentLink {
        session_id: "child".to_owned(),
        parent_session_id: "session-rebuild".to_owned(),
        spawn_event_id: Some("rebuild-event".to_owned()),
        title: Some("child agent".to_owned()),
        status: SessionStatus::Completed,
    }];
    store
        .upsert_file_batch(
            &state("file-rebuild", 1, 1),
            &summary("session-rebuild", "sessions/rollout.jsonl", 1),
            &events,
            &links,
            &[("rebuild-event".to_owned(), "rebuild marker".to_owned())],
        )
        .expect("insert rebuild fixture");
    let before = store.all_session_summaries().expect("summaries before");
    assert_eq!(before.len(), 1);

    store.rebuild_reset().expect("reset index");
    assert!(store
        .all_session_summaries()
        .expect("summaries after reset")
        .is_empty());
    assert!(store
        .get_file_state("file-rebuild")
        .expect("state after reset")
        .is_none());

    store
        .upsert_file_batch(
            &state("file-rebuild", 1, 1),
            &summary("session-rebuild", "sessions/rollout.jsonl", 1),
            &events,
            &links,
            &[("rebuild-event".to_owned(), "rebuild marker".to_owned())],
        )
        .expect("rebuild fixture");
    assert_eq!(
        store
            .all_session_summaries()
            .expect("summaries after rebuild"),
        before
    );
}

#[test]
fn incremental_fts_updates_preserve_existing_session_terms_across_batches() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let first = event("session-a", "event-a", 0, 0, "alpha summary");
    let mut summary_a = summary("session-a", "sessions/a.jsonl", 1);
    summary_a.source_file = "sessions/a.jsonl".to_owned();
    let state_a = IndexedFileState {
        file_key: "file-a".to_owned(),
        relative_path: "sessions/a.jsonl".to_owned(),
        size_bytes: 10,
        mtime_ns: 1,
        byte_offset: 10,
        last_line: 1,
        parser_version: "parser-test-v1".to_owned(),
        status: "complete".to_owned(),
    };
    store
        .upsert_file_batch(
            &state_a,
            &summary_a,
            &[first],
            &[],
            &[("event-a".to_owned(), "ExtraSecretToken".to_owned())],
        )
        .expect("index first session");

    let second = event("session-b", "event-b", 0, 0, "beta summary");
    let mut summary_b = summary("session-b", "sessions/b.jsonl", 1);
    summary_b.source_file = "sessions/b.jsonl".to_owned();
    let state_b = IndexedFileState {
        file_key: "file-b".to_owned(),
        relative_path: "sessions/b.jsonl".to_owned(),
        size_bytes: 10,
        mtime_ns: 2,
        byte_offset: 10,
        last_line: 1,
        parser_version: "parser-test-v1".to_owned(),
        status: "complete".to_owned(),
    };
    store
        .upsert_file_batch(
            &state_b,
            &summary_b,
            &[second],
            &[],
            &[("event-b".to_owned(), "SecondToken".to_owned())],
        )
        .expect("index second session");

    let preserved = store
        .search_events("ExtraSecretToken", None, None, 10)
        .expect("extra token from first session stays searchable");
    assert_eq!(preserved.len(), 1);
    assert_eq!(preserved[0].event_id, "event-a");
}

#[test]
fn fts_search_handles_underscores_hyphens_and_fts_operators_without_phrase_error() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let first = event(
        "session-hyphen-1",
        "evt-exec-1",
        0,
        0,
        "exec_command ran foo-bar",
    );
    let mut summary_a = summary("session-hyphen-1", "sessions/hyphen.jsonl", 1);
    summary_a.source_file = "sessions/hyphen.jsonl".to_owned();
    store
        .upsert_file_batch(&state("file-hyphen", 10, 1), &summary_a, &[first], &[], &[])
        .expect("index delimited terms");

    let underscore_hits = store
        .search_events("exec_command", None, None, 10)
        .expect("underscore search must not raise phrase error");
    assert_eq!(underscore_hits.len(), 1);

    let hyphen_hits = store
        .search_events("foo-bar", None, None, 10)
        .expect("hyphenated search must not raise phrase error");
    assert_eq!(hyphen_hits.len(), 1);
}

#[test]
fn list_sessions_ranks_timestamped_sessions_above_missing_timestamps() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let mut null_session = summary("z-null-session", "sessions/null.jsonl", 1);
    null_session.started_at = None;
    null_session.updated_at = None;
    store
        .upsert_file_batch(
            &state("file-null", 10, 1),
            &null_session,
            &[event("z-null-session", "evt-n", 0, 0, "null time")],
            &[],
            &[],
        )
        .expect("index null timestamp session");

    let mut dated_session = summary("a-dated-session", "sessions/dated.jsonl", 1);
    dated_session.source_file = "sessions/dated.jsonl".to_owned();
    dated_session.started_at = Some("2026-05-01T09:00:00Z".to_owned());
    dated_session.updated_at = Some("2026-05-01T09:05:00Z".to_owned());
    store
        .upsert_file_batch(
            &state("file-dated", 10, 1),
            &dated_session,
            &[event("a-dated-session", "evt-d", 0, 0, "dated")],
            &[],
            &[],
        )
        .expect("index dated session");

    let listed = store
        .list_sessions(None, None, 10, 0)
        .expect("list sessions");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].id, "a-dated-session");
    assert_eq!(listed[1].id, "z-null-session");
}
