//! Explicit, previewed JSON and Markdown export for redacted session data.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;

use crate::discovery::ensure_outside_codex_home;
use crate::error::CoreError;
use crate::model::{EventStatus, ExportFormat, ExportPreview, SessionDetailPage, SubagentLink};
use crate::redact::Redactor;

const EXPORT_WARNING: &str =
    "Export has been automatically redacted; review manually before sharing.";
static TEMP_EXPORT_SEQ: AtomicU64 = AtomicU64::new(0);

/// Build a redacted export preview. The returned content is intended to be
/// shown to the user and explicitly confirmed before writing to disk.
pub fn preview_export(
    page: &SessionDetailPage,
    format: ExportFormat,
    redactor: &Redactor,
) -> Result<ExportPreview, CoreError> {
    let (summary, mut redacted_count) = redactor.redact_summary(&page.summary);
    let session_id = summary.id.clone();

    let mut events = Vec::with_capacity(page.events.len());
    for event in &page.events {
        let (redacted, count) = redactor.redact_event(event);
        redacted_count += count;
        events.push(redacted);
    }
    events.sort_by_key(|event| event.ordinal);

    let mut subagents = Vec::with_capacity(page.subagents.len());
    for subagent in &page.subagents {
        let (redacted, count) = redactor.redact_subagent_link(subagent);
        redacted_count += count;
        subagents.push(redacted);
    }

    let content = match format {
        ExportFormat::Json => {
            let payload = json!({
                "summary": summary,
                "events": events,
                "total_events": page.total_events,
                "offset": page.offset,
                "has_more": page.has_more,
                "subagents": subagents,
            });
            serde_json::to_string_pretty(&payload).map_err(CoreError::json)?
        }
        ExportFormat::Markdown => render_markdown(
            &summary,
            &events,
            page.total_events,
            page.offset,
            page.has_more,
            &subagents,
        )?,
    };

    Ok(ExportPreview {
        session_id,
        format,
        redacted_count,
        content,
        warnings: vec![EXPORT_WARNING.to_owned()],
    })
}

/// Write an already-created preview to a path outside the read-only Codex
/// source directory.
pub fn write_export_file(
    target_path: &Path,
    preview: &ExportPreview,
    codex_home: Option<&Path>,
) -> Result<(), CoreError> {
    if let Some(home) = codex_home {
        ensure_outside_codex_home(target_path, home)?;
    }

    let parent = target_path
        .parent()
        .ok_or_else(|| CoreError::invalid_argument("export target must have a parent directory"))?;
    let name = target_path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CoreError::invalid_argument("export target must have a valid file name"))?;

    let mut temp_path = None;
    let mut temp_file = None;
    for _ in 0..32 {
        let seq = TEMP_EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{name}.{}.{seq}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp_path = Some(candidate);
                temp_file = Some(file);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(CoreError::io("create temporary export", &candidate, error)),
        }
    }
    let temp_path = temp_path.ok_or_else(|| {
        CoreError::io(
            "create temporary export",
            target_path,
            std::io::Error::from(std::io::ErrorKind::AlreadyExists),
        )
    })?;
    let mut file = temp_file.ok_or_else(|| {
        CoreError::io(
            "open temporary export",
            &temp_path,
            std::io::Error::other("missing temporary export handle"),
        )
    })?;
    if let Err(error) = file
        .write_all(preview.content.as_bytes())
        .and_then(|()| file.flush())
    {
        drop(file);
        let _ = fs::remove_file(&temp_path);
        return Err(CoreError::io("write temporary export", &temp_path, error));
    }
    drop(file);
    if let Err(error) = fs::rename(&temp_path, target_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(CoreError::io("finalize export", target_path, error));
    }
    Ok(())
}

fn render_markdown(
    summary: &crate::model::SessionSummary,
    events: &[crate::model::CanonicalEvent],
    total_events: u64,
    offset: u64,
    has_more: bool,
    subagents: &[SubagentLink],
) -> Result<String, CoreError> {
    let mut output = String::new();
    output.push_str("# Agent Session Export\n\n");
    output.push_str("> ");
    output.push_str(EXPORT_WARNING);
    output.push_str("\n\n## Metadata\n\n");
    output.push_str("| Field | Value |\n| --- | --- |\n");
    push_table_row(&mut output, "Session ID", &summary.id);
    push_table_row(&mut output, "Title", &summary.title);
    push_table_row(&mut output, "Working directory", &summary.cwd_display);
    push_table_row(
        &mut output,
        "Model",
        summary.model.as_deref().unwrap_or("unknown"),
    );
    push_table_row(&mut output, "Status", &format!("{:?}", summary.status));
    push_table_row(
        &mut output,
        "Started",
        summary.started_at.as_deref().unwrap_or("unknown"),
    );
    push_table_row(
        &mut output,
        "Updated",
        summary.updated_at.as_deref().unwrap_or("unknown"),
    );
    push_table_row(&mut output, "Source", &summary.source_file);
    push_table_row(
        &mut output,
        "Events in page",
        &summary.event_count.to_string(),
    );
    push_table_row(&mut output, "Total events", &total_events.to_string());
    push_table_row(&mut output, "Page offset", &offset.to_string());
    push_table_row(&mut output, "Has more", &has_more.to_string());

    output.push_str("\n## Subagents\n\n");
    if subagents.is_empty() {
        output.push_str("No subagents.\n");
    } else {
        output.push_str("| Session ID | Parent | Title | Status |\n| --- | --- | --- | --- |\n");
        for subagent in subagents {
            push_table_row_values(
                &mut output,
                &[
                    &subagent.session_id,
                    &subagent.parent_session_id,
                    subagent.title.as_deref().unwrap_or("unknown"),
                    &format!("{:?}", subagent.status),
                ],
            );
        }
    }

    output.push_str("\n## Timeline\n\n");
    if events.is_empty() {
        output.push_str("No events.\n");
        return Ok(output);
    }
    for event in events {
        let label = event_label(event);
        output.push_str("### ");
        output.push_str(&event.ordinal.to_string());
        output.push_str(" · ");
        output.push_str(label);
        output.push_str(" · ");
        output.push_str(&event.kind);
        output.push_str("\n\n");
        push_table_row(&mut output, "Actor", &event.actor);
        push_table_row(&mut output, "Status", &format!("{:?}", event.status));
        if let Some(timestamp) = event.timestamp.as_deref() {
            push_table_row(&mut output, "Timestamp", timestamp);
        }
        if let Some(tool_name) = event.tool_name.as_deref() {
            push_table_row(&mut output, "Tool", tool_name);
        }
        push_table_row(&mut output, "Summary", &event.summary);
        output.push_str("\n```json\n");
        let event_json = serde_json::to_string_pretty(event).map_err(CoreError::json)?;
        output.push_str(&event_json);
        output.push_str("\n```\n\n");
    }
    Ok(output)
}

fn event_label(event: &crate::model::CanonicalEvent) -> &'static str {
    if event.status == EventStatus::Error || event.kind.to_ascii_lowercase().contains("error") {
        "Error"
    } else if event.tool_name.is_some() || event.kind.to_ascii_lowercase().contains("tool") {
        "Tool call"
    } else if event.kind.to_ascii_lowercase().contains("diff") {
        "Diff"
    } else {
        "Turn"
    }
}

fn push_table_row(output: &mut String, field: &str, value: &str) {
    output.push('|');
    output.push_str(field);
    output.push('|');
    output.push_str(&escape_table(value));
    output.push_str("|\n");
}

fn push_table_row_values(output: &mut String, values: &[&str]) {
    output.push('|');
    for value in values {
        output.push_str(&escape_table(value));
        output.push('|');
    }
    output.push('\n');
}

fn escape_table(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', "<br>")
}
