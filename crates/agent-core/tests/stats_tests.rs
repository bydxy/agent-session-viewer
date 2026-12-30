use agent_core::model::{
    CanonicalEvent, CompatibilityStatus, EventStatus, SessionStatus, SessionSummary, SourceLocation,
};
use agent_core::stats::{compute_session_timing, compute_stats_overview};
use serde_json::json;

fn session(
    id: &str,
    model: Option<&str>,
    errors: u64,
    token_input: Option<u64>,
    token_output: Option<u64>,
    token_total: Option<u64>,
) -> SessionSummary {
    SessionSummary {
        id: id.to_owned(),
        title: id.to_owned(),
        cwd_display: "<cwd>".to_owned(),
        model: model.map(str::to_owned),
        status: if errors > 0 {
            SessionStatus::Error
        } else {
            SessionStatus::Completed
        },
        started_at: None,
        updated_at: None,
        event_count: 0,
        tool_calls: 0,
        errors,
        token_total,
        token_input,
        token_output,
        source_file: "session.jsonl".to_owned(),
        compatibility: CompatibilityStatus::Supported,
    }
}

fn event(
    id: &str,
    session_id: &str,
    timestamp: Option<&str>,
    status: EventStatus,
    compatibility: CompatibilityStatus,
    tool_name: Option<&str>,
) -> CanonicalEvent {
    CanonicalEvent {
        id: id.to_owned(),
        session_id: session_id.to_owned(),
        turn_id: None,
        ordinal: 0,
        timestamp: timestamp.map(str::to_owned),
        kind: "event_msg".to_owned(),
        record_type: None,
        payload_type: None,
        actor: "tool".to_owned(),
        status,
        tool_name: tool_name.map(str::to_owned),
        summary: id.to_owned(),
        source: SourceLocation {
            file: "session.jsonl".to_owned(),
            line: 1,
            byte_offset: 0,
        },
        compatibility,
        compatibility_reason: None,
        data: json!({}),
        extensions: json!({}),
        raw: json!({}),
    }
}

#[test]
fn empty_input_has_no_fabricated_token_total() {
    let overview = compute_stats_overview(&[], &[]);

    assert_eq!(overview.total_sessions, 0);
    assert_eq!(overview.total_events, 0);
    assert_eq!(overview.total_errors, 0);
    assert_eq!(overview.token_input, None);
    assert_eq!(overview.token_output, None);
    assert_eq!(overview.token_total, None);
    assert_eq!(overview.unknown_token_sessions, 0);
    assert!(overview.models.is_empty());
    assert!(overview.tools.is_empty());
}

#[test]
fn mixed_token_sessions_sum_known_values_and_count_unknown_values() {
    let sessions = vec![
        session("known", Some("gpt"), 0, Some(10), Some(20), Some(30)),
        session("unknown", Some("gpt"), 0, None, None, None),
    ];

    let overview = compute_stats_overview(&sessions, &[]);

    assert_eq!(overview.token_input, Some(10));
    assert_eq!(overview.token_output, Some(20));
    assert_eq!(overview.token_total, Some(30));
    assert_eq!(overview.unknown_token_sessions, 1);
}

#[test]
fn overview_counts_errors_tools_and_sorts_groups_deterministically() {
    let sessions = vec![
        session("s1", Some("zeta"), 1, Some(1), Some(2), Some(3)),
        session("s2", None, 0, None, None, None),
        session("s3", None, 0, Some(4), Some(5), Some(9)),
        session("s4", Some("alpha"), 0, Some(6), Some(7), Some(13)),
    ];
    let events = vec![
        event(
            "e1",
            "s1",
            None,
            EventStatus::Error,
            CompatibilityStatus::Supported,
            Some("shell"),
        ),
        event(
            "e2",
            "s1",
            None,
            EventStatus::Retry,
            CompatibilityStatus::Supported,
            Some("shell"),
        ),
        event(
            "e3",
            "s2",
            None,
            EventStatus::Neutral,
            CompatibilityStatus::ParseError,
            Some("apply_patch"),
        ),
        event(
            "e4",
            "s3",
            None,
            EventStatus::Success,
            CompatibilityStatus::Supported,
            Some("shell"),
        ),
        event(
            "e5",
            "s4",
            None,
            EventStatus::Error,
            CompatibilityStatus::Supported,
            Some("apply_patch"),
        ),
    ];

    let overview = compute_stats_overview(&sessions, &events);

    assert_eq!(overview.total_sessions, 4);
    assert_eq!(overview.total_events, 5);
    assert_eq!(overview.total_errors, 3);
    assert_eq!(overview.unknown_token_sessions, 1);
    assert_eq!(overview.models[0].model, "unknown");
    assert_eq!(overview.models[0].sessions, 2);
    assert_eq!(overview.models[1].model, "alpha");
    assert_eq!(overview.models[2].model, "zeta");
    assert_eq!(overview.tools[0].tool_name, "shell");
    assert_eq!(overview.tools[0].calls, 3);
    assert_eq!(overview.tools[0].errors, 1);
    assert_eq!(overview.tools[1].tool_name, "apply_patch");
    assert_eq!(overview.tools[1].calls, 2);
    assert_eq!(overview.tools[1].errors, 2);
}

#[test]
fn session_timing_handles_rfc3339_offsets_and_milliseconds() {
    let events = vec![
        event(
            "e1",
            "s1",
            Some("2026-01-01T00:00:00.500Z"),
            EventStatus::Running,
            CompatibilityStatus::Supported,
            None,
        ),
        event(
            "ignored",
            "other",
            Some("2026-01-01T00:00:00Z"),
            EventStatus::Neutral,
            CompatibilityStatus::Supported,
            None,
        ),
        event(
            "e2",
            "s1",
            Some("2026-01-01T08:00:01.750+08:00"),
            EventStatus::Success,
            CompatibilityStatus::Supported,
            None,
        ),
    ];

    let timing = compute_session_timing("s1", &events);

    assert_eq!(timing.session_id, "s1");
    assert_eq!(
        timing.first_timestamp.as_deref(),
        Some("2026-01-01T00:00:00.500Z")
    );
    assert_eq!(
        timing.last_timestamp.as_deref(),
        Some("2026-01-01T08:00:01.750+08:00")
    );
    assert_eq!(timing.duration_ms, Some(1_250));
    assert_eq!(timing.tool_calls, 0);
    assert_eq!(timing.error_count, 0);
    assert_eq!(timing.retry_count, 0);
}

#[test]
fn session_timing_counts_tools_errors_retries_and_rejects_clock_regression() {
    let events = vec![
        event(
            "e1",
            "s1",
            Some("2026-01-01T00:00:02Z"),
            EventStatus::Retry,
            CompatibilityStatus::Supported,
            Some("shell"),
        ),
        event(
            "e2",
            "s1",
            Some("2026-01-01T00:00:01Z"),
            EventStatus::Error,
            CompatibilityStatus::ParseError,
            Some("shell"),
        ),
    ];

    let timing = compute_session_timing("s1", &events);

    assert_eq!(timing.duration_ms, None);
    assert_eq!(timing.tool_calls, 2);
    assert_eq!(timing.error_count, 1);
    assert_eq!(timing.retry_count, 1);
}

#[test]
fn session_timing_requires_two_valid_timestamps() {
    let events = vec![event(
        "e1",
        "s1",
        Some("invalid"),
        EventStatus::Neutral,
        CompatibilityStatus::Supported,
        None,
    )];

    let timing = compute_session_timing("s1", &events);

    assert_eq!(timing.first_timestamp, None);
    assert_eq!(timing.last_timestamp, None);
    assert_eq!(timing.duration_ms, None);
}
