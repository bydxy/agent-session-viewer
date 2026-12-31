use agent_core::model::SessionSourceAdapter;
use agent_core::model::{CompatibilityStatus, EventStatus, SessionStatus};
use agent_core::parser::{
    parse_rollout_file, parse_rollout_incremental, parse_rollout_incremental_with_session,
    read_session_index_hints, CodexAdapter,
};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use tempfile::tempdir;

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/sanitized")
        .join(path)
}

#[test]
fn parses_basic_rollout_and_metadata() {
    let path = fixture("basic/sessions/2026/05/01/rollout-basic.jsonl");
    let batch = parse_rollout_file(&path, "sessions/2026/05/01/rollout-basic.jsonl").unwrap();
    assert_eq!(batch.session_id, "session-basic-001");
    assert_eq!(batch.events.len(), 16);
    assert_eq!(batch.summary.tool_calls, 3);
    assert_eq!(batch.summary.token_total, Some(70));
    assert_eq!(batch.summary.token_input, Some(42));
    assert_eq!(batch.summary.token_output, Some(28));
    assert!(batch
        .events
        .iter()
        .any(|e| e.kind == "response_item" && e.tool_name.as_deref() == Some("exec_command")));
    assert!(batch
        .events
        .iter()
        .all(|e| e.source.file == "sessions/2026/05/01/rollout-basic.jsonl"));
}

#[test]
fn parses_unknown_and_malformed_lines_without_stopping() {
    let path = fixture("edge-cases/sessions/2026/05/02/rollout-malformed-and-unknown.jsonl");
    let batch = parse_rollout_file(&path, "edge-cases.jsonl").unwrap();
    assert!(batch
        .events
        .iter()
        .any(|e| e.compatibility == CompatibilityStatus::ParseError
            && e.status == EventStatus::Error));
    assert!(batch
        .events
        .iter()
        .any(|e| e.compatibility == CompatibilityStatus::Unknown));
    assert!(batch
        .events
        .iter()
        .any(|e| e.compatibility == CompatibilityStatus::Partial));
    assert!(batch.events.len() >= 8);
}

#[test]
fn preserves_partial_trailing_line_and_resumes_at_byte_offset() {
    let path = fixture("edge-cases/sessions/2026/05/02/rollout-partial.jsonl");
    let first = parse_rollout_incremental(&path, "partial.jsonl", 0, 0, 0).unwrap();
    assert_eq!(first.events.len(), 2);
    assert!(first.pending_partial.is_some());
    let full = fs::read(&path).unwrap();
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    tmp.write_all(&full[..first.next_byte_offset as usize])
        .unwrap();
    tmp.write_all(b" line\"}]}}\n").unwrap();
    let resumed = parse_rollout_incremental(
        tmp.path(),
        "partial.jsonl",
        first.next_byte_offset,
        first.next_line_number,
        first.events.len() as u64,
    )
    .unwrap();
    assert_eq!(resumed.events.len(), 1);
    assert_eq!(resumed.events[0].ordinal, 2);
}

#[test]
fn supports_empty_and_zstd_rollouts() {
    let empty = fixture("edge-cases/sessions/2026/05/02/rollout-empty.jsonl");
    let result = parse_rollout_file(&empty, "empty.jsonl").unwrap();
    assert!(result.events.is_empty());
    assert_eq!(result.next_byte_offset, 0);
    let zst = fixture("compressed/sessions/2026/05/03/rollout-compressed.jsonl.zst");
    let compressed = parse_rollout_file(&zst, "compressed.jsonl.zst").unwrap();
    assert!(!compressed.events.is_empty());
}

#[test]
fn links_subagents_and_reads_index_hints() {
    let parent = fixture("subagents/sessions/2026/05/01/rollout-parent.jsonl");
    let child = fixture("subagents/sessions/2026/05/01/rollout-child-worker.jsonl");
    let parent_batch = parse_rollout_file(&parent, "parent.jsonl").unwrap();
    assert_eq!(parent_batch.summary.status, SessionStatus::Completed);
    let child_batch = parse_rollout_file(&child, "child.jsonl").unwrap();
    assert!(parent_batch
        .subagents
        .iter()
        .any(|l| l.session_id == "session-child-worker-001"));
    assert!(child_batch
        .subagents
        .iter()
        .any(|l| l.parent_session_id == "session-parent-001"));
    let hints = read_session_index_hints(&fixture("basic/session_index.jsonl")).unwrap();
    assert_eq!(
        hints["session-basic-001"].title.as_deref(),
        Some("Sanitized fixture inspection")
    );
    assert_eq!(CodexAdapter.adapter_id(), "codex");
}

#[test]
fn reads_session_index_aliases_and_nested_rollout_metadata() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("session_index.jsonl");
    fs::write(
        &path,
        concat!(
            "{\"id\":\"alias-id\",\"thread_name\":\"Alias title\",\"created_at\":\"2026-05-01T10:00:00Z\",\"updated_at\":\"2026-05-01T10:05:00Z\",\"workdir\":\"/work/alias\",\"rollout\":{\"path\":\"sessions/2026/05/01/rollout-alias.jsonl\"}}\n",
            "{\"session_id\":\"canonical-id\",\"title\":\"Canonical\",\"cwd\":\"/work/canonical\"}\n"
        )
        .as_bytes(),
    )
    .unwrap();

    let hints = read_session_index_hints(&path).unwrap();
    let alias = hints.get("alias-id").expect("alias id should be indexed");
    assert_eq!(alias.title.as_deref(), Some("Alias title"));
    assert_eq!(alias.cwd.as_deref(), Some("/work/alias"));
    assert_eq!(
        alias.rollout_path.as_deref(),
        Some("sessions/2026/05/01/rollout-alias.jsonl")
    );
    assert_eq!(hints["canonical-id"].title.as_deref(), Some("Canonical"));
}

#[test]
fn parses_legacy_top_level_records_without_payload_wrapper() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("legacy.jsonl");
    fs::write(
        &path,
        concat!(
            "{\"type\":\"session_meta\",\"id\":\"legacy-session\",\"cwd\":\"/work/legacy\",\"model\":\"gpt-legacy\"}\n",
            "{\"type\":\"message\",\"role\":\"user\",\"content\":\"inspect this\"}\n",
            "{\"type\":\"function_call\",\"call_id\":\"legacy-call\",\"name\":\"shell\",\"arguments\":\"echo ok\"}\n",
            "{\"type\":\"function_call_output\",\"call_id\":\"legacy-call\",\"exit_code\":0,\"output\":\"ok\"}\n",
            "{\"type\":\"task_complete\",\"status\":\"completed\"}\n"
        )
        .as_bytes(),
    )
    .unwrap();

    let batch = parse_rollout_file(&path, "legacy.jsonl").unwrap();
    assert_eq!(batch.session_id, "legacy-session");
    assert_eq!(batch.summary.cwd_display, "/work/legacy");
    assert_eq!(batch.summary.model.as_deref(), Some("gpt-legacy"));
    assert_eq!(batch.summary.tool_calls, 1);
    assert_eq!(batch.summary.status, SessionStatus::Completed);
    assert!(batch.events.iter().any(|event| {
        event.payload_type.as_deref() == Some("message") && event.summary.contains("inspect this")
    }));
    assert!(batch.events.iter().any(|event| {
        event.payload_type.as_deref() == Some("function_call_output")
            && event.status != agent_core::model::EventStatus::Error
    }));
}

#[test]
fn incremental_append_uses_exact_offsets() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("rollout.jsonl");
    fs::write(
        &path,
        b"{\"type\":\"session_meta\",\"payload\":{\"session_id\":\"s\"}}\n",
    )
    .unwrap();
    let first = parse_rollout_incremental(&path, "rollout.jsonl", 0, 0, 0).unwrap();
    let expected = fs::metadata(&path).unwrap().len();
    assert_eq!(first.next_byte_offset, expected);
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(
        file,
        "{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"task_complete\"}}}}"
    )
    .unwrap();
    let second = parse_rollout_incremental(
        &path,
        "rollout.jsonl",
        first.next_byte_offset,
        first.next_line_number,
        first.events.len() as u64,
    )
    .unwrap();
    assert_eq!(second.events.len(), 1);
    assert_eq!(second.events[0].source.byte_offset, expected);
}

#[test]
fn basic_events_have_unique_ids_and_rich_message_summaries() {
    let path = fixture("basic/sessions/2026/05/01/rollout-basic.jsonl");
    let batch = parse_rollout_file(&path, "basic.jsonl").unwrap();
    let ids = batch
        .events
        .iter()
        .map(|event| event.id.as_str())
        .collect::<HashSet<_>>();
    assert_eq!(ids.len(), batch.events.len());
    let messages = batch
        .events
        .iter()
        .filter(|event| event.payload_type.as_deref() == Some("message"))
        .map(|event| event.summary.as_str())
        .collect::<Vec<_>>();
    assert!(messages
        .iter()
        .any(|summary| summary.contains("Inspect the demo fixture")));
    assert!(messages
        .iter()
        .any(|summary| summary.contains("sanitized demo fixture")));
    let output = batch
        .events
        .iter()
        .find(|event| event.payload_type.as_deref() == Some("function_call_output"))
        .unwrap();
    assert_eq!(output.id, "call-basic-read:output:6");
}

#[test]
fn incremental_with_session_preserves_parent_and_links_agent_message() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("child.jsonl");
    fs::write(
        &path,
        b"{\"type\":\"response_item\",\"payload\":{\"type\":\"agent_message\",\"session_id\":\"child-session\",\"parent_session_id\":\"parent-session\",\"message\":\"child update\"}}\n",
    )
    .unwrap();
    let batch = parse_rollout_incremental_with_session(
        &path,
        "child.jsonl",
        Some("parent-session"),
        0,
        0,
        0,
    )
    .unwrap();
    assert_eq!(batch.session_id, "parent-session");
    assert_eq!(batch.events[0].session_id, "parent-session");
    assert!(batch.subagents.iter().any(
        |link| link.session_id == "child-session" && link.parent_session_id == "parent-session"
    ));
}

#[test]
fn parses_real_codex_timestamp_id_token_usage_and_tool_failure() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("real-shape.jsonl");
    fs::write(
        &path,
        concat!(
            "{\"type\":\"session_meta\",\"timestamp\":\"2026-05-01T11:00:00Z\",\"payload\":{\"id\":\"real-session\",\"cwd\":\"/<USER_HOME>/workspace\"}}\n",
            "{\"type\":\"event_msg\",\"timestamp\":\"2026-05-01T11:00:01Z\",\"payload\":{\"type\":\"token_count\",\"status\":\"streaming\",\"info\":{\"last_token_usage\":{\"input_tokens\":5,\"output_tokens\":3,\"total_tokens\":8}}}}\n",
            "{\"type\":\"response_item\",\"timestamp\":\"2026-05-01T11:00:02Z\",\"payload\":{\"type\":\"custom_tool_call_output\",\"call_id\":\"failed-call\",\"exit_code\":2,\"output\":\"command failed\"}}\n"
        )
        .as_bytes(),
    )
    .unwrap();
    let batch = parse_rollout_file(&path, "real-shape.jsonl").unwrap();
    assert_eq!(batch.session_id, "real-session");
    assert_eq!(batch.summary.cwd_display, "/<USER_HOME>/workspace");
    assert_eq!(
        batch.summary.started_at.as_deref(),
        Some("2026-05-01T11:00:00Z")
    );
    assert_eq!(
        batch.summary.updated_at.as_deref(),
        Some("2026-05-01T11:00:02Z")
    );
    assert_eq!(batch.summary.token_input, Some(5));
    assert_eq!(batch.summary.token_output, Some(3));
    assert_eq!(batch.summary.token_total, Some(8));
    let tool_output = batch
        .events
        .iter()
        .find(|event| event.payload_type.as_deref() == Some("custom_tool_call_output"))
        .unwrap();
    assert_eq!(
        tool_output.timestamp.as_deref(),
        Some("2026-05-01T11:00:02Z")
    );
    assert!(tool_output.extensions.get("timestamp").is_none());
    assert_eq!(tool_output.status, EventStatus::Error);
    assert_eq!(batch.summary.status, SessionStatus::Active);
}

#[test]
fn parse_rollout_incremental_chunked_matches_batch_parse_and_bounds_chunk_size() {
    use agent_core::parser::parse_rollout_incremental_chunked;

    let dir = tempdir().unwrap();
    let path = dir.path().join("chunked.jsonl");
    let mut raw = String::new();
    raw.push_str("{\"type\":\"session_meta\",\"timestamp\":\"2026-05-01T11:00:00Z\",\"payload\":{\"id\":\"chunked-session\",\"cwd\":\"/<USER_HOME>/demo\",\"model\":\"gpt-test\"}}\n");
    for index in 0..240 {
        if index % 40 == 5 {
            raw.push_str("{broken json line\n");
        } else if index % 30 == 2 {
            raw.push_str("{\"type\":\"event_msg\",\"timestamp\":\"2026-05-01T11:00:01Z\",\"payload\":{\"type\":\"token_count\",\"status\":\"streaming\",\"info\":{\"last_token_usage\":{\"input_tokens\":10,\"output_tokens\":5,\"total_tokens\":15}}}}\n");
        } else if index % 2 == 0 {
            raw.push_str(&format!(
                "{{\"type\":\"response_item\",\"timestamp\":\"2026-05-01T11:00:02Z\",\"payload\":{{\"type\":\"function_call\",\"call_id\":\"call-{index}\",\"name\":\"shell\",\"arguments\":\"{{\\\"command\\\":\\\"echo {index}\\\"}}\"}}}}\n"
            ));
        } else {
            raw.push_str(&format!(
                "{{\"type\":\"response_item\",\"timestamp\":\"2026-05-01T11:00:03Z\",\"payload\":{{\"type\":\"function_call_output\",\"call_id\":\"call-{index}\",\"exit_code\":{},\"output\":\"ok\"}}}}\n",
                if index % 15 == 1 { 1 } else { 0 }
            ));
        }
    }
    raw.push_str("{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"assistant\",\"content\":\"unterminated");
    fs::write(&path, raw.as_bytes()).unwrap();

    let expected =
        parse_rollout_incremental(&path, "sessions/chunked.jsonl", 0, 0, 0).expect("batch");

    let mut chunk_events = Vec::new();
    let mut chunks = Vec::new();
    parse_rollout_incremental_chunked(
        &path,
        "sessions/chunked.jsonl",
        None,
        0,
        0,
        0,
        false,
        64,
        |chunk| {
            assert!(chunk.events.len() <= 64);
            chunk_events.extend(chunk.events.iter().cloned());
            chunks.push(chunk);
            Ok(())
        },
    )
    .expect("chunked");

    assert!(chunks.len() >= 4);
    let last = chunks.last().expect("final chunk");
    assert_eq!(chunk_events, expected.events);
    assert_eq!(last.summary, expected.summary);
    assert_eq!(last.next_byte_offset, expected.next_byte_offset);
    assert_eq!(last.next_line_number, expected.next_line_number);
    assert_eq!(last.pending_partial, expected.pending_partial);
}

#[test]
fn truncated_zstd_archive_returns_error_instead_of_committing_partial_data() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("truncated.jsonl.zst");
    let raw = "{\"type\":\"session_meta\",\"timestamp\":\"2026-05-01T11:00:00Z\",\"payload\":{\"id\":\"sess-zst-trunc\"}}\n{\"type\":\"response_item\",\"timestamp\":\"2026-05-01T11:00:01Z\",\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"type\":\"text\",\"text\":\"hello\"}]}}\n";
    let mut encoded = zstd::stream::encode_all(raw.as_bytes(), 3).expect("compress");
    // Drop the trailing frame bytes so decoding fails at EOF drain after reading lines.
    encoded.truncate(encoded.len().saturating_sub(4));
    fs::write(&path, encoded).unwrap();

    let res = agent_core::parser::parse_rollout_incremental_chunked(
        &path,
        "sessions/truncated.jsonl.zst",
        None,
        0,
        0,
        0,
        true,
        128,
        |_| Ok(()),
    );
    assert!(
        res.is_err(),
        "truncated zst archive must surface decode error"
    );
}
