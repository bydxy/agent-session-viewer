//! Explicit, previewed JSON and Markdown export for redacted session data.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::json;

use crate::error::CoreError;
use crate::model::{EventStatus, ExportFormat, ExportPreview, SessionDetailPage, SubagentLink};
use crate::redact::Redactor;

const EXPORT_WARNING: &str =
    "Export has been automatically redacted; review manually before sharing.";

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
        let (redacted, count) = redact_subagent(subagent, redactor);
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
    let target = normalized_path(target_path)?;
    if let Some(home) = codex_home {
        let home = normalized_path(home)?;
        if is_within(&home, &target) {
            return Err(CoreError::invalid_argument(
                "export target must be outside codex_home",
            ));
        }
    }

    let parent = target
        .parent()
        .ok_or_else(|| CoreError::invalid_argument("export target must have a parent directory"))?;
    let name = target
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CoreError::invalid_argument("export target must have a valid file name"))?;
    let temp_path = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    if let Err(error) = fs::write(&temp_path, preview.content.as_bytes()) {
        return Err(CoreError::io("write temporary export", &temp_path, error));
    }
    if let Err(error) = fs::rename(&temp_path, &target) {
        let _ = fs::remove_file(&temp_path);
        return Err(CoreError::io("finalize export", &target, error));
    }
    Ok(())
}

fn redact_subagent(subagent: &SubagentLink, redactor: &Redactor) -> (SubagentLink, u64) {
    let (session_id, mut count) = redactor.redact_envelope_id(&subagent.session_id);
    let (parent_session_id, added) = redactor.redact_envelope_id(&subagent.parent_session_id);
    count += added;
    let (spawn_event_id, added) = subagent
        .spawn_event_id
        .as_deref()
        .map(|item| {
            let (redacted, c) = redactor.redact_envelope_id(item);
            (Some(redacted), c)
        })
        .unwrap_or((None, 0));
    count += added;
    let (title, added) = redact_optional(&subagent.title, redactor);
    count += added;

    (
        SubagentLink {
            session_id,
            parent_session_id,
            spawn_event_id,
            title,
            status: subagent.status,
        },
        count,
    )
}

fn redact_optional(value: &Option<String>, redactor: &Redactor) -> (Option<String>, u64) {
    value
        .as_deref()
        .map(|item| {
            let (redacted, count) = redactor.redact_str(item);
            (Some(redacted), count)
        })
        .unwrap_or_else(|| (None, 0))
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

fn normalized_path(path: &Path) -> Result<PathBuf, CoreError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| CoreError::invalid_argument("cannot determine current directory"))?
            .join(path)
    };
    if absolute.exists() {
        return fs::canonicalize(&absolute)
            .map_err(|error| CoreError::io("canonicalize", &absolute, error));
    }
    if let Some(parent) = absolute.parent() {
        if parent.exists() {
            let canonical_parent = fs::canonicalize(parent)
                .map_err(|error| CoreError::io("canonicalize", parent, error))?;
            if let Some(name) = absolute.file_name() {
                return Ok(canonical_parent.join(name));
            }
        }
    }
    Ok(clean_path(&absolute))
}

fn clean_path(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            other => result.push(other.as_os_str()),
        }
    }
    result
}

fn is_within(base: &Path, target: &Path) -> bool {
    let base = comparison_key(base);
    let target = comparison_key(target);
    target == base || target.starts_with(&(base + "/"))
}

fn comparison_key(path: &Path) -> String {
    let mut value = path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    while value.ends_with('/') && value.len() > 1 {
        value.pop();
    }
    value
}
