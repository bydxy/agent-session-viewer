use serde::{Deserialize, Serialize};

/// A source position in a read-only session artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SourceLocation {
    /// A relative or already-redacted source file identifier.
    pub file: String,
    /// One-indexed line number in the source file.
    pub line: u64,
    /// Byte offset at the beginning of the source record.
    pub byte_offset: u64,
}

/// Compatibility of a source record with the current parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompatibilityStatus {
    /// The record type and payload are fully understood.
    Supported,
    /// The record envelope is understood, with one or more unknown details.
    Partial,
    /// The source record is not recognized.
    Unknown,
    /// The source record could not be parsed.
    ParseError,
    /// The source format is recognized but is not decoded yet.
    Unsupported,
}

/// Runtime outcome represented by an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventStatus {
    /// The event has no active outcome.
    Neutral,
    /// The operation represented by the event is in progress.
    Running,
    /// The operation completed successfully.
    Success,
    /// The operation is being attempted again.
    Retry,
    /// The operation failed.
    Error,
}

/// A normalized event shared by the core, CLI, desktop host, and web client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CanonicalEvent {
    pub id: String,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub ordinal: u64,
    pub timestamp: Option<String>,
    pub kind: String,
    pub record_type: Option<String>,
    pub payload_type: Option<String>,
    pub actor: String,
    pub status: EventStatus,
    pub tool_name: Option<String>,
    pub summary: String,
    pub source: SourceLocation,
    pub compatibility: CompatibilityStatus,
    pub compatibility_reason: Option<String>,
    pub data: serde_json::Value,
    pub extensions: serde_json::Value,
    pub raw: serde_json::Value,
}

/// Lifecycle state of a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Active,
    Completed,
    Error,
    Unknown,
}

/// Aggregated display information for one session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub cwd_display: String,
    pub model: Option<String>,
    pub status: SessionStatus,
    pub started_at: Option<String>,
    pub updated_at: Option<String>,
    pub event_count: u64,
    pub tool_calls: u64,
    pub errors: u64,
    pub token_total: Option<u64>,
    pub token_input: Option<u64>,
    pub token_output: Option<u64>,
    pub source_file: String,
    pub compatibility: CompatibilityStatus,
}

/// A link from a session to a child or parent sub-agent session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SubagentLink {
    pub session_id: String,
    pub parent_session_id: String,
    pub spawn_event_id: Option<String>,
    pub title: Option<String>,
    pub status: SessionStatus,
}

/// A paged session response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionDetailPage {
    pub summary: SessionSummary,
    pub events: Vec<CanonicalEvent>,
    pub total_events: u64,
    pub offset: u64,
    pub has_more: bool,
    pub subagents: Vec<SubagentLink>,
}

/// One event match returned by full-text search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchHit {
    pub session_id: String,
    pub event_id: String,
    pub ordinal: u64,
    pub timestamp: Option<String>,
    pub actor: String,
    pub kind: String,
    pub snippet: String,
    pub source: SourceLocation,
    pub compatibility: CompatibilityStatus,
}

/// Read-only health and indexing information for the running application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppDiagnostics {
    pub codex_home_display: Option<String>,
    pub index_db_ready: bool,
    pub indexed_sessions: u64,
    pub indexed_events: u64,
    pub parse_errors: u64,
    pub unknown_events: u64,
    pub last_error: Option<String>,
    pub parser_version: String,
    pub source: SourceDiagnostics,
}

/// Read-only metadata discovered from the configured Codex source tree.
///
/// Paths are already display-safe and the scan only inspects directory and
/// file metadata. The source rollout contents remain untouched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SourceDiagnostics {
    pub origin: Option<String>,
    pub root_found: bool,
    pub sessions_found: bool,
    pub archived_sessions_found: bool,
    pub session_index_found: bool,
    pub state_sqlite_found: bool,
    pub rollout_files: u64,
    pub archived_rollout_files: u64,
    pub warnings: Vec<String>,
}

/// An output format supported by the redacted export pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Json,
    Markdown,
}

/// A redacted export preview that must be confirmed before writing a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ExportPreview {
    pub session_id: String,
    pub format: ExportFormat,
    pub redacted_count: u64,
    pub content: String,
    pub warnings: Vec<String>,
}

/// Aggregated token and event statistics for one model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelUsageStat {
    pub model: String,
    pub sessions: u64,
    pub token_input: Option<u64>,
    pub token_output: Option<u64>,
    pub token_total: Option<u64>,
}

/// Aggregated invocation statistics for one tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolUsageStat {
    pub tool_name: String,
    pub calls: u64,
    pub errors: u64,
}

/// Aggregated statistics across the indexed archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StatsOverview {
    pub total_sessions: u64,
    pub total_events: u64,
    pub total_errors: u64,
    pub token_input: Option<u64>,
    pub token_output: Option<u64>,
    pub token_total: Option<u64>,
    pub unknown_token_sessions: u64,
    pub models: Vec<ModelUsageStat>,
    pub tools: Vec<ToolUsageStat>,
}

/// A coalesced notification describing source/index changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ArchiveUpdateBatch {
    pub added_sessions: u64,
    pub updated_session_ids: Vec<String>,
    pub new_events: u64,
    pub parse_errors: u64,
    pub indexing_in_progress: bool,
}

/// Common interface implemented by each read-only session source.
pub trait SessionSourceAdapter {
    /// Stable identifier for this source adapter.
    fn adapter_id(&self) -> &'static str;
    /// Parser version used by this adapter.
    fn parser_version(&self) -> &'static str;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compatibility_status_uses_kebab_case() {
        let value =
            serde_json::to_value(CompatibilityStatus::ParseError).expect("status should serialize");
        assert_eq!(value, json!("parse-error"));
    }

    #[test]
    fn event_status_uses_kebab_case() {
        let value = serde_json::to_value(EventStatus::Neutral).expect("status should serialize");
        assert_eq!(value, json!("neutral"));
    }

    #[test]
    fn canonical_event_serializes_all_frozen_fields() {
        let event = CanonicalEvent {
            id: "event-1".to_string(),
            session_id: "session-1".to_string(),
            turn_id: Some("turn-1".to_string()),
            ordinal: 1,
            timestamp: Some("2026-12-31T00:00:00Z".to_string()),
            kind: "event_msg".to_string(),
            record_type: Some("event_msg".to_string()),
            payload_type: Some("task_started".to_string()),
            actor: "system".to_string(),
            status: EventStatus::Running,
            tool_name: None,
            summary: "started".to_string(),
            source: SourceLocation {
                file: "session.jsonl".to_string(),
                line: 1,
                byte_offset: 0,
            },
            compatibility: CompatibilityStatus::Supported,
            compatibility_reason: None,
            data: json!({"ok": true}),
            extensions: json!({}),
            raw: json!({"type": "event_msg"}),
        };
        let serialized = serde_json::to_value(event).expect("event should serialize");
        assert_eq!(serialized["status"], json!("running"));
        assert_eq!(serialized["source"]["byte_offset"], json!(0));
        assert!(serialized.get("extensions").is_some());
        assert!(serialized.get("raw").is_some());
    }

    #[test]
    fn stats_keep_missing_token_metrics_as_none() {
        let stats = StatsOverview {
            total_sessions: 1,
            total_events: 2,
            total_errors: 0,
            token_input: None,
            token_output: None,
            token_total: None,
            unknown_token_sessions: 1,
            models: Vec::new(),
            tools: Vec::new(),
        };
        assert_eq!(stats.token_total, None);
    }
}
