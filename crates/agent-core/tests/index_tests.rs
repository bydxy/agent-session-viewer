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

#[test]
fn compute_stats_overview_sql_matches_in_memory_aggregation() {
    use agent_core::stats::compute_stats_overview;

    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");

    let mut s1 = summary("s1", "sessions/s1.jsonl", 2);
    s1.model = Some("gpt-5".to_owned());
    s1.token_input = Some(100);
    s1.token_output = Some(50);
    s1.token_total = Some(150);
    s1.errors = 1;
    let mut e1 = event("s1", "e1", 0, 0, "first tool");
    e1.tool_name = Some("exec_command".to_owned());
    e1.status = EventStatus::Success;
    let mut e2 = event("s1", "e2", 1, 50, "failed tool");
    e2.tool_name = Some("exec_command".to_owned());
    e2.status = EventStatus::Error;
    let link = SubagentLink {
        session_id: "s2".to_owned(),
        parent_session_id: "s1".to_owned(),
        spawn_event_id: Some("e1".to_owned()),
        title: Some("Child".to_owned()),
        status: SessionStatus::Completed,
    };
    store
        .upsert_file_batch(
            &state("file-s1", 100, 2),
            &s1,
            &[e1.clone(), e2.clone()],
            std::slice::from_ref(&link),
            &[],
        )
        .expect("insert s1");

    let mut s2 = summary("s2", "sessions/s2.jsonl", 1);
    s2.model = None;
    s2.status = SessionStatus::Error;
    s2.errors = 0;
    s2.token_input = None;
    s2.token_output = None;
    s2.token_total = None;
    let mut e3 = event("s2", "e3", 0, 0, "parse failure");
    e3.tool_name = None;
    e3.status = EventStatus::Neutral;
    e3.compatibility = CompatibilityStatus::ParseError;
    let mut s2_state = state("file-s2", 40, 1);
    s2_state.relative_path = "sessions/s2.jsonl".to_owned();
    store
        .upsert_file_batch(&s2_state, &s2, std::slice::from_ref(&e3), &[], &[])
        .expect("insert s2");

    let expected = compute_stats_overview(&[s1.clone(), s2], &[e1, e2, e3]);
    let actual = store.compute_stats_overview().expect("sql stats");
    assert_eq!(actual, expected);

    let by_source = store
        .get_session_summary_by_source("sessions/s1.jsonl")
        .expect("lookup by source")
        .expect("summary exists");
    assert_eq!(by_source.0, s1);
    assert_eq!(by_source.1, vec![link]);
}

#[test]
fn parent_and_child_indexing_order_never_duplicates_subagent_links() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let parent = summary("parent-1", "sessions/rollout-parent.jsonl", 1);
    let parent_link = SubagentLink {
        session_id: "child-1".to_owned(),
        parent_session_id: "parent-1".to_owned(),
        spawn_event_id: Some("parent-1:4".to_owned()),
        title: None,
        status: SessionStatus::Unknown,
    };
    let mut parent_state = state("file-parent", 60, 1);
    parent_state.relative_path = "sessions/rollout-parent.jsonl".to_owned();
    store
        .upsert_file_batch(
            &parent_state,
            &parent,
            &[event("parent-1", "parent-1:4", 0, 0, "spawn child")],
            &[parent_link],
            &[],
        )
        .expect("insert parent first");

    let mut child = summary("child-1", "sessions/rollout-child.jsonl", 1);
    child.status = SessionStatus::Completed;
    let child_link = SubagentLink {
        session_id: "child-1".to_owned(),
        parent_session_id: "parent-1".to_owned(),
        spawn_event_id: None,
        title: Some("Child Worker".to_owned()),
        status: SessionStatus::Completed,
    };
    let mut child_state = state("file-child", 50, 1);
    child_state.relative_path = "sessions/rollout-child.jsonl".to_owned();
    store
        .upsert_file_batch(
            &child_state,
            &child,
            &[event("child-1", "child-1:1", 0, 0, "child message")],
            std::slice::from_ref(&child_link),
            &[],
        )
        .expect("insert child second");

    // Incremental chunk/tail append on parent must retain earlier chunk spawn link.
    let mut parent_append = state("file-parent", 120, 2);
    parent_append.relative_path = "sessions/rollout-parent.jsonl".to_owned();
    store
        .upsert_file_batch_with_mode(
            &parent_append,
            &parent,
            &[event("parent-1", "parent-1:5", 1, 1, "parent continues")],
            &[],
            &[],
            Some(false),
        )
        .expect("append parent rollout");

    let detail = store
        .get_session_detail("parent-1", 0, 50)
        .expect("get parent detail")
        .expect("parent detail exists");
    assert_eq!(detail.subagents.len(), 1);
    assert_eq!(
        detail.subagents[0].spawn_event_id.as_deref(),
        Some("parent-1:4")
    );
    assert_eq!(detail.subagents[0].status, SessionStatus::Completed);

    // Replacing child rollout later must NOT delete parent-owned spawn link.
    let child_replace = summary("child-1", "sessions/rollout-child.jsonl", 1);
    let mut replace_state = state("file-child", 30, 1);
    replace_state.relative_path = "sessions/rollout-child.jsonl".to_owned();
    store
        .upsert_file_batch_with_mode(
            &replace_state,
            &child_replace,
            &[event("child-1", "child-1:1-v2", 0, 0, "reloaded child")],
            &[],
            &[],
            Some(true),
        )
        .expect("replace child rollout");
    let detail_after = store
        .get_session_detail("parent-1", 0, 50)
        .expect("get parent detail after child replace")
        .expect("parent exists");
    assert_eq!(detail_after.subagents.len(), 1);
    assert_eq!(
        detail_after.subagents[0].spawn_event_id.as_deref(),
        Some("parent-1:4")
    );

    // Re-attach child-owned link, then replace parent rollout without spawn link -> retains child fallback link.
    let mut child_restore_state = state("file-child", 55, 2);
    child_restore_state.relative_path = "sessions/rollout-child.jsonl".to_owned();
    store
        .upsert_file_batch_with_mode(
            &child_restore_state,
            &child,
            &[event("child-1", "child-1:2-v2", 1, 1, "restored child")],
            &[child_link],
            &[],
            Some(false),
        )
        .expect("restore child link");
    let mut parent_replace = summary("parent-1", "sessions/rollout-parent.jsonl", 1);
    parent_replace.status = SessionStatus::Completed;
    let mut parent_replace_state = state("file-parent", 25, 1);
    parent_replace_state.relative_path = "sessions/rollout-parent.jsonl".to_owned();
    store
        .upsert_file_batch_with_mode(
            &parent_replace_state,
            &parent_replace,
            &[event("parent-1", "parent-1:1-v2", 0, 0, "reloaded parent")],
            &[],
            &[],
            Some(true),
        )
        .expect("replace parent rollout");
    let detail_after_parent = store
        .get_session_detail("parent-1", 0, 50)
        .expect("get parent detail after parent replace")
        .expect("parent exists");
    assert_eq!(detail_after_parent.subagents.len(), 1);
    assert_eq!(detail_after_parent.subagents[0].session_id, "child-1");
}

#[test]
fn search_redacts_source_snippets_and_export_snapshot_preserves_raw() {
    let temp = TempDir::new().expect("temp dir");
    fs::create_dir_all(temp.path().join("sessions")).expect("sessions dir");
    let rollout_path = temp.path().join("sessions/rollout-sec.jsonl");
    let raw_line = format!(
        r#"{{"type":"custom_future_event","timestamp":"2026-12-31T01:00:00Z","custom_payload":42,"note":"Bearer super_secret_token_99 {}{} /{}/alice/repo"}}"#,
        "sk-", "live-secret987654321", "Users"
    );
    fs::write(&rollout_path, format!("{raw_line}\n")).expect("write rollout");

    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let mut sec_event = event(
        "sec-1",
        "sec-1:1",
        0,
        0,
        "custom_future_event Bearer [REDACTED]",
    );
    sec_event.compatibility = CompatibilityStatus::Unknown;
    sec_event.raw = serde_json::from_str(&raw_line).expect("parse raw line");
    let mut st = state("file-sec", raw_line.len() as u64 + 1, 1);
    st.relative_path = "sessions/rollout-sec.jsonl".to_owned();
    store
        .upsert_file_batch(
            &st,
            &summary("sec-1", "sessions/rollout-sec.jsonl", 1),
            &[sec_event],
            &[],
            &[("sec-1:1".to_owned(), "custom_future_event".to_owned())],
        )
        .expect("insert secret event");

    let hits = store
        .search_events("custom_future_event", Some("sec-1"), Some(temp.path()), 10)
        .expect("search hits");
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].snippet.contains("super_secret_token_99"));
    assert!(!hits[0]
        .snippet
        .contains(&format!("{}{}", "sk-", "live-secret")));
    assert!(!hits[0].snippet.contains(&format!("/{}/alice", "Users")));

    let export_page = store
        .get_session_detail_for_export("sec-1")
        .expect("export snapshot")
        .expect("export session exists");
    assert_eq!(export_page.events.len(), 1);
    assert_eq!(export_page.events[0].raw["custom_payload"], json!(42));
}

#[test]
fn search_redacts_malicious_metadata_fields() {
    let mut store = IndexStore::open_in_memory("parser-test-v1").expect("open index");
    let mut secret_event = event("session-bad-1", "evt-bad-1", 0, 0, "searchablekeyword");
    let leaky_actor = format!("{}{} alice@example.org", "sk-", "meta9876543210");
    let leaky_kind = format!("Bearer {} custom_kind", "tokensecret999");
    let leaky_source = concat!(
        "C:",
        "\\Users\\",
        "secretowner",
        "\\sessions\\rollout.jsonl"
    );
    secret_event.actor = leaky_actor;
    secret_event.kind = leaky_kind;

    let mut bad_summary = summary("session-bad-1", leaky_source, 1);
    bad_summary.source_file = leaky_source.to_owned();
    let mut bad_state = state("file-bad", 50, 1);
    bad_state.relative_path = leaky_source.to_owned();

    store
        .upsert_file_batch(
            &bad_state,
            &bad_summary,
            &[secret_event],
            &[],
            &[("evt-bad-1".to_owned(), "searchablekeyword".to_owned())],
        )
        .expect("insert metadata secret");

    let hits = store
        .search_events("searchablekeyword", Some("session-bad-1"), None, 10)
        .expect("search metadata");
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].actor.contains("meta9876543210"));
    assert!(!hits[0].actor.contains("alice@example.org"));
    assert!(!hits[0].kind.contains("tokensecret999"));
    assert!(!hits[0].source.file.contains("secretowner"));
}

#[test]
fn read_source_snippet_enforces_confinement_and_rejects_symlink_escape() {
    let base = TempDir::new().expect("temp dir");
    let home = base.path().join("codex-home");
    let outside = base.path().join("outside");
    fs::create_dir_all(home.join("sessions")).expect("home sessions");
    fs::create_dir_all(&outside).expect("outside dir");
    let outside_secret = outside.join("secret.jsonl");
    fs::write(&outside_secret, "CONFIDENTIAL_OUTSIDE_TOKEN\n").expect("write outside");

    assert!(!agent_core::index::is_confined_source_path(&home, &outside));
    assert!(agent_core::index::is_confined_source_path(
        &home,
        &home.join("sessions/rollout.jsonl")
    ));

    let link_path = home.join("sessions/rollout-link.jsonl");
    #[cfg(unix)]
    let link_res = std::os::unix::fs::symlink(&outside_secret, &link_path);
    #[cfg(windows)]
    let link_res = std::os::windows::fs::symlink_file(&outside_secret, &link_path);

    if link_res.is_ok() {
        let mut store = IndexStore::open_in_memory("parser-test-v1").expect("store");
        let ev = event("sym-1", "sym-1:1", 0, 0, "findme_symlink_safe");
        let mut st = state("file-sym", 40, 1);
        st.relative_path = "sessions/rollout-link.jsonl".to_owned();
        store
            .upsert_file_batch(
                &st,
                &summary("sym-1", "sessions/rollout-link.jsonl", 1),
                &[ev],
                &[],
                &[("sym-1:1".to_owned(), "findme_symlink_safe".to_owned())],
            )
            .expect("insert symlink row");
        let hits = store
            .search_events("findme_symlink_safe", Some("sym-1"), Some(&home), 10)
            .expect("search");
        assert_eq!(hits.len(), 1);
        assert!(!hits[0].snippet.contains("CONFIDENTIAL_OUTSIDE_TOKEN"));
        assert_eq!(hits[0].snippet, "findme_symlink_safe");
    }

    let real_sub = home.join("sessions/real_sub");
    fs::create_dir_all(&real_sub).expect("real sub");
    let real_file = real_sub.join("rollout-real.jsonl");
    fs::write(&real_file, "ok line\n").expect("write real");
    let link_sub = home.join("sessions/link_sub");
    #[cfg(unix)]
    let dir_link_res = std::os::unix::fs::symlink(&real_sub, &link_sub);
    #[cfg(windows)]
    let dir_link_res = std::os::windows::fs::symlink_dir(&real_sub, &link_sub);
    if dir_link_res.is_ok() {
        let confined = agent_core::discovery::open_confined_regular_file(
            &link_sub.join("rollout-real.jsonl"),
            Some(&home),
        );
        assert!(
            confined.is_err(),
            "internal symlink directory segment inside CODEX_HOME must be rejected"
        );
    }

    let ro_db = base.path().join("ro-index.sqlite");
    {
        let writer = IndexStore::open(&ro_db, "parser-test-v1").expect("writer open");
        drop(writer);
    }
    let reader = IndexStore::open_read_only(&ro_db, "parser-test-v1").expect("read-only open");
    assert_eq!(reader.all_session_summaries().expect("ro read").len(), 0);
    assert!(IndexStore::open_read_only(&ro_db, "different-parser").is_err());
}

#[test]
fn read_only_paged_snapshot_queries_remain_consistent_under_concurrent_wal_writer() {
    let base = tempfile::tempdir().expect("dir");
    let db_path = base.path().join("snapshot.sqlite");
    let mut writer = IndexStore::open(&db_path, "parser-test-v1").expect("writer");
    let ev1 = event("snap-1", "snap-1:1", 0, 0, "snapshot_needle_token");
    writer
        .upsert_file_batch(
            &state("snap-file-1", 40, 1),
            &summary("snap-1", "sessions/snap-1.jsonl", 1),
            &[ev1],
            &[],
            &[("snap-1:1".to_owned(), "snapshot_needle_token".to_owned())],
        )
        .expect("insert snap-1");

    let reader = IndexStore::open_read_only(&db_path, "parser-test-v1").expect("ro open");
    // Writer commits a second session after reader opens; reader's transactional paged calls must stay consistent.
    let ev2 = event("snap-2", "snap-2:1", 0, 0, "snapshot_needle_token");
    writer
        .upsert_file_batch(
            &state("snap-file-2", 40, 1),
            &summary("snap-2", "sessions/snap-2.jsonl", 1),
            &[ev2],
            &[],
            &[("snap-2:1".to_owned(), "snapshot_needle_token".to_owned())],
        )
        .expect("insert snap-2");

    let (sessions, session_total) = reader
        .list_sessions_paged(None, None, 50, 0)
        .expect("list_sessions_paged on read-only");
    assert_eq!(session_total, 2);
    assert_eq!(sessions.len() as u64, session_total);

    let (hits, search_total) = reader
        .search_events_paged("snapshot_needle_token", None, None, 50, 0)
        .expect("search_events_paged on read-only");
    assert_eq!(search_total, 2);
    assert_eq!(hits.len() as u64, search_total);

    let detail = reader
        .get_session_detail("snap-1", 0, 50)
        .expect("get_session_detail on read-only")
        .expect("session exists");
    assert_eq!(detail.total_events, 1);
    assert_eq!(detail.events.len(), 1);
}
