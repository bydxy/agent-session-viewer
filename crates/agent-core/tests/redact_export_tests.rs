use std::path::Path;

use agent_core::error::CoreError;
use agent_core::export::{preview_export, write_export_file};
use agent_core::model::{
    CanonicalEvent, CompatibilityStatus, EventStatus, ExportFormat, SessionDetailPage,
    SessionStatus, SessionSummary, SourceLocation, SubagentLink,
};
use agent_core::redact::Redactor;
use serde_json::json;
use tempfile::tempdir;

fn sample_summary() -> SessionSummary {
    SessionSummary {
        id: "session-1".to_owned(),
        title: format!("Review {}", concat!("sk-", "LiveMockSecret000001")),
        cwd_display: concat!("C:", "\\Users\\", "SyntheticUser", "\\project").to_owned(),
        model: Some("gpt-test".to_owned()),
        status: SessionStatus::Completed,
        started_at: Some("2026-12-31T00:00:00Z".to_owned()),
        updated_at: Some("2026-12-31T00:01:00Z".to_owned()),
        event_count: 1,
        tool_calls: 1,
        errors: 0,
        token_total: Some(10),
        token_input: Some(6),
        token_output: Some(4),
        source_file: "sessions/rollout.jsonl".to_owned(),
        compatibility: CompatibilityStatus::Supported,
    }
}

fn sample_event() -> CanonicalEvent {
    CanonicalEvent {
        id: "event-1".to_owned(),
        session_id: "session-1".to_owned(),
        turn_id: Some("turn-1".to_owned()),
        ordinal: 1,
        timestamp: Some("2026-12-31T00:00:30Z".to_owned()),
        kind: "response_item".to_owned(),
        record_type: Some("response_item".to_owned()),
        payload_type: Some("function_call".to_owned()),
        actor: "assistant".to_owned(),
        status: EventStatus::Success,
        tool_name: Some("shell".to_owned()),
        summary: "tool call".to_owned(),
        source: SourceLocation {
            file: concat!(
                "C:",
                "\\Users\\",
                "SyntheticUser",
                "\\project\\rollout.jsonl"
            )
            .to_owned(),
            line: 2,
            byte_offset: 12,
        },
        compatibility: CompatibilityStatus::Supported,
        compatibility_reason: None,
        data: json!({
            "function_call": {
                "arguments": {
                    "signature": concat!("Bearer ", "lowercase-token-123456789"),
                    "user_id": "acct-private-42",
                    "body": concat!("ghp_", "TestAlpha00000001")
                }
            }
        }),
        extensions: json!({"notes": "safe"}),
        raw: json!({
            "type": "response_item",
            "custom_tool_call": {
                "input": concat!("sk-", "LiveMockSecret000001")
            }
        }),
    }
}

#[test]
fn redacts_paths_credentials_keys_embedded_secrets_and_accounts() {
    let redactor = Redactor::new().expect("redactor should compile its patterns");
    let windows = concat!(
        "C:",
        "\\Users\\",
        "SyntheticUser",
        "\\project\\src\\main.rs"
    );
    let posix = concat!("/home/", "SyntheticUser", "/project/src/main.rs");
    let unc = concat!("\\\\", "server", "\\share\\project\\file.rs");
    let github = concat!("ghp_", "TestAlpha00000001");
    let provider = concat!("sk-", "LiveMockSecret000001");
    let aws = concat!("AKIA", "TESTEXAMPLE00001");
    let input = format!(
        "{windows} {posix} {unc} https://user:token@example.test/org/repo.git {github} {provider} {aws} person@example.test"
    );

    let (output, count) = redactor.redact_str(&input);

    assert!(count >= 8);
    assert!(!output.contains("SyntheticUser"));
    assert!(!output.contains(github));
    assert!(!output.contains(provider));
    assert!(!output.contains(aws));
    assert!(!output.contains("person@example.test"));
    assert!(output.contains("[REDACTED_GIT_REMOTE]"));
    assert!(output.contains("[REDACTED_EMAIL]"));
    assert!(output.contains("<USER_HOME>"));
    let (twice, twice_count) = redactor.redact_str(&output);
    assert_eq!(twice, output);
    assert_eq!(twice_count, 0);
}

#[test]
fn tool_arguments_are_never_exempted_by_signature_or_user_id_keys() {
    let redactor = Redactor::new().expect("redactor should compile its patterns");
    let uuid = "123e4567-e89b-12d3-a456-426614174000";
    let token = concat!("Bearer ", "lowercase-token-123456789");
    let value = json!({
        "session_meta": {"id": uuid},
        "function_call": {
            "arguments": {
                "signature": token,
                "user_id": concat!("sk-", "LiveMockSecret000001")
            }
        },
        "custom_tool_call": {
            "input": {"signature": concat!("gho_", "TestAlpha00000001")}
        }
    });

    let (redacted, count) = redactor.redact_json(&value, &[]);

    assert!(count >= 3);
    assert_eq!(redacted["session_meta"]["id"], json!(uuid));
    assert_ne!(
        redacted["function_call"]["arguments"]["signature"],
        json!(token)
    );
    assert_eq!(
        redacted["function_call"]["arguments"]["user_id"],
        json!("[REDACTED_ACCOUNT]")
    );
    assert_ne!(
        redacted["custom_tool_call"]["input"]["signature"],
        json!(concat!("gho_", "TestAlpha00000001"))
    );
}

#[test]
fn canonical_event_and_summary_are_redacted_without_losing_structure() {
    let redactor = Redactor::new().expect("redactor should compile its patterns");
    let event = sample_event();
    let summary = sample_summary();

    let (event, event_count) = redactor.redact_event(&event);
    let (summary, summary_count) = redactor.redact_summary(&summary);

    assert!(event_count > 0);
    assert!(summary_count > 0);
    assert!(!event.source.file.contains("SyntheticUser"));
    assert!(!event.data.to_string().contains("ghp_"));
    assert!(!event.raw.to_string().contains("sk-"));
    assert_eq!(summary.source_file, "sessions/rollout.jsonl");
    assert!(!summary.title.contains("sk-"));
}

#[test]
fn preview_contains_warning_and_redacted_json_and_markdown() {
    let redactor = Redactor::new().expect("redactor should compile its patterns");
    let page = SessionDetailPage {
        summary: sample_summary(),
        events: vec![sample_event()],
        total_events: 1,
        offset: 0,
        has_more: false,
        subagents: vec![SubagentLink {
            session_id: "child-1".to_owned(),
            parent_session_id: "session-1".to_owned(),
            spawn_event_id: Some("event-1".to_owned()),
            title: Some("child".to_owned()),
            status: SessionStatus::Completed,
        }],
    };
    let warning = "Export has been automatically redacted; review manually before sharing.";

    let json_preview = preview_export(&page, ExportFormat::Json, &redactor).expect("json preview");
    assert!(json_preview.redacted_count > 0);
    assert!(json_preview.warnings.iter().any(|item| item == warning));
    let parsed: serde_json::Value =
        serde_json::from_str(&json_preview.content).expect("preview should be valid json");
    assert!(!parsed.to_string().contains("LiveMockSecret"));

    let markdown_preview =
        preview_export(&page, ExportFormat::Markdown, &redactor).expect("markdown preview");
    assert!(markdown_preview.content.contains("## Metadata"));
    assert!(markdown_preview.content.contains("```json"));
    assert!(markdown_preview.content.contains("function_call"));
    assert!(!markdown_preview.content.contains("TestAlpha00000001"));
}

#[test]
fn write_export_rejects_codex_home_and_writes_outside_atomically() {
    let redactor = Redactor::new().expect("redactor should compile its patterns");
    let page = SessionDetailPage {
        summary: sample_summary(),
        events: Vec::new(),
        total_events: 0,
        offset: 0,
        has_more: false,
        subagents: Vec::new(),
    };
    let preview = preview_export(&page, ExportFormat::Json, &redactor).expect("preview");
    let root = tempdir().expect("temporary root");
    let codex_home = root.path().join("codex-home");
    std::fs::create_dir_all(&codex_home).expect("codex home");

    let inside = codex_home.join("export.json");
    let error = write_export_file(&inside, &preview, Some(&codex_home))
        .expect_err("codex home must remain read-only");
    assert!(matches!(error, CoreError::InvalidArgument { .. }));
    assert!(!inside.exists());

    let outside = root.path().join("export.json");
    write_export_file(&outside, &preview, Some(&codex_home)).expect("outside export");
    assert_eq!(
        std::fs::read_to_string(Path::new(&outside)).expect("export content"),
        preview.content
    );
    let leftovers: Vec<_> = std::fs::read_dir(root.path())
        .expect("read output dir")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
}

#[test]
fn canonical_uuid_session_identifiers_remain_correlated_across_redaction() {
    let redactor = Redactor::new().expect("redactor should compile its patterns");
    let uuid = "0195a1b2-7c8d-7000-8000-abcdef012345";
    let mut summary = sample_summary();
    summary.id = uuid.to_owned();
    let mut event = sample_event();
    event.session_id = uuid.to_owned();
    event.turn_id = Some("0195a1b2-7c8d-7111-8000-abcdef012345".to_owned());

    let page = SessionDetailPage {
        summary,
        events: vec![event],
        total_events: 1,
        offset: 0,
        has_more: false,
        subagents: Vec::new(),
    };
    let preview = preview_export(&page, ExportFormat::Json, &redactor).expect("preview");
    assert_eq!(preview.session_id, uuid);
    let parsed: serde_json::Value = serde_json::from_str(&preview.content).expect("valid json");
    assert_eq!(parsed["summary"]["id"], json!(uuid));
    assert_eq!(parsed["events"][0]["session_id"], json!(uuid));
}

#[test]
fn redacts_stringified_json_tool_arguments_and_inline_assignments() {
    let redactor = Redactor::new().expect("redactor should compile its patterns");
    let raw = json!({
        "type": "response_item",
        "payload": {
            "type": "function_call",
            "arguments": "{\"password\":\"secret-pass-value\",\"cookie\":\"session=cookie-val\",\"user_id\":\"user-42\"}",
            "command": "curl -H foo password=inline-pass cookie=inline-cookie"
        }
    });
    let (redacted, count) = redactor.redact_json(&raw, &["raw"]);
    assert!(count >= 5);
    let dumped = serde_json::to_string(&redacted).expect("serialize");
    assert!(!dumped.contains("secret-pass-value"));
    assert!(!dumped.contains("cookie-val"));
    assert!(!dumped.contains("user-42"));
    assert!(!dumped.contains("inline-pass"));
    assert!(!dumped.contains("inline-cookie"));
    let (second, second_count) = redactor.redact_json(&redacted, &["raw"]);
    assert_eq!(second, redacted);
    assert_eq!(second_count, 0);
}
