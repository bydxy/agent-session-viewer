//! Protocol-position-scoped secret and path redaction engine.

use std::borrow::Cow;
use std::sync::OnceLock;

use regex::{Captures, Regex};
use serde_json::{Map, Value};

use crate::error::CoreError;
use crate::model::{
    CanonicalEvent, SearchHit, SessionDetailPage, SessionSummary, SourceLocation, SubagentLink,
};

const REDACTED: &str = "[REDACTED]";
const REDACTED_ACCOUNT: &str = "[REDACTED_ACCOUNT]";
static SHARED_REDACTOR: OnceLock<Redactor> = OnceLock::new();

/// A compiled redaction policy used by views and exports.
pub struct Redactor {
    windows_path: Regex,
    posix_home_path: Regex,
    git_remote: Regex,
    bearer: Regex,
    provider_secret: Regex,
    aws_key: Regex,
    uuid: Regex,
    hex_secret: Regex,
    email: Regex,
    account_identifier: Regex,
    json_kv_secret: Regex,
    json_kv_account: Regex,
    inline_kv_secret: Regex,
}

impl Redactor {
    /// Return a process-wide shared redactor instance to avoid recompiling regexes repeatedly.
    pub fn shared() -> Result<&'static Self, CoreError> {
        if let Some(cached) = SHARED_REDACTOR.get() {
            return Ok(cached);
        }
        let compiled = Self::new()?;
        let _ = SHARED_REDACTOR.set(compiled);
        SHARED_REDACTOR
            .get()
            .ok_or_else(|| CoreError::redaction_failed("shared redactor initialization failed"))
    }

    /// Compile the redaction policy. Compilation is fallible so a malformed
    /// policy can never silently disable redaction.
    pub fn new() -> Result<Self, CoreError> {
        Ok(Self {
            windows_path: compile_pattern(
                r#"(?i)(?:[a-z]:[\\/][^\s"'<>|]+|\\\\[^\s"'<>|]+(?:[\\/][^\s"'<>|]+)+)"#,
                "windows path",
            )?,
            posix_home_path: compile_pattern(
                r#"(?i)/(?:users|home)/[^\s"'<>|]+(?:/[^\s"'<>|]+)*"#,
                "POSIX home path",
            )?,
            git_remote: compile_pattern(
                r"(?i)https://[^\s/@:]+(?::[^\s/@]*)?@[^\s]+",
                "git remote",
            )?,
            bearer: compile_pattern(r"(?i)\bbearer\s+[A-Za-z0-9._~+/=-]{8,}", "bearer token")?,
            provider_secret: compile_pattern(
                r"(?i)\b(?:sk-|ghp_|gho_|github_pat_)[A-Za-z0-9_-]{12,}",
                "provider token",
            )?,
            aws_key: compile_pattern(r"(?i)\bAKIA[0-9A-Z]{16}\b", "AWS key")?,
            uuid: compile_pattern(
                r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b",
                "UUID secret",
            )?,
            hex_secret: compile_pattern(r"(?i)\b[0-9a-f]{32,}\b", "hex secret")?,
            email: compile_pattern(r"(?i)\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b", "email")?,
            account_identifier: compile_pattern(
                r"(?i)\b(?:acct|account|user)[_-](?:id[_-]?)?[A-Za-z0-9][A-Za-z0-9._-]{2,}\b",
                "account identifier",
            )?,
            json_kv_secret: compile_pattern(
                r#"(?i)("(?:api[_-]?key|access[_-]?token|refresh[_-]?token|session[_-]?token|client[_-]?secret|password|passwd|secret|cookie|authorization|token)"\s*:\s*")([^"\\]*(?:\\.[^"\\]*)*)(")"#,
                "JSON credential key",
            )?,
            json_kv_account: compile_pattern(
                r#"(?i)("(?:user[_-]?id|account[_-]?id|account|username|login)"\s*:\s*")([^"\\]*(?:\\.[^"\\]*)*)(")"#,
                "JSON account key",
            )?,
            inline_kv_secret: compile_pattern(
                r#"(?i)(\b(?:api[_-]?key|access[_-]?token|refresh[_-]?token|session[_-]?token|client[_-]?secret|password|passwd|secret|cookie)\s*=\s*)([^\s"'&,;]+)"#,
                "inline credential assignment",
            )?,
        })
    }

    /// Redact structural identifiers (`id`, `session_id`, `turn_id`) while
    /// preserving standard clean UUIDs needed for session correlation. Non-UUID
    /// values undergo complete redaction including embedded UUID and hex rules.
    pub fn redact_envelope_id(&self, value: &str) -> (String, u64) {
        if is_clean_uuid(value) {
            return (value.to_owned(), 0);
        }
        self.redact_str(value)
    }

    /// Redact arbitrary display text and return the number of replacements.
    pub fn redact_str(&self, input: &str) -> (String, u64) {
        let (cow, mut count) = self.redact_cow_without_uuid(Cow::Borrowed(input));
        let (cow, uuid_count) = replace_literal_cow(&self.uuid, cow, REDACTED);
        count += uuid_count;
        let (cow, hex_count) = replace_literal_cow(&self.hex_secret, cow, REDACTED);
        count += hex_count;
        (cow.into_owned(), count)
    }

    fn redact_cow_without_uuid<'a>(&self, input: Cow<'a, str>) -> (Cow<'a, str>, u64) {
        let (mut cow, mut count) =
            replace_literal_cow(&self.git_remote, input, "[REDACTED_GIT_REMOTE]");

        let (next, path_count) = replace_paths_cow(&self.windows_path, cow);
        cow = next;
        count += path_count;
        let (next, path_count) = replace_paths_cow(&self.posix_home_path, cow);
        cow = next;
        count += path_count;

        let (next, bearer_count) = replace_literal_cow(&self.bearer, cow, "Bearer [REDACTED]");
        cow = next;
        count += bearer_count;
        let (next, provider_count) = replace_literal_cow(&self.provider_secret, cow, REDACTED);
        cow = next;
        count += provider_count;
        let (next, aws_count) = replace_literal_cow(&self.aws_key, cow, REDACTED);
        cow = next;
        count += aws_count;
        let (next, email_count) = replace_literal_cow(&self.email, cow, "[REDACTED_EMAIL]");
        cow = next;
        count += email_count;
        let (next, account_count) = replace_accounts_cow(&self.account_identifier, cow);
        cow = next;
        count += account_count;
        let (next, kv_count) = replace_kv_literal_cow(&self.json_kv_secret, cow, REDACTED);
        cow = next;
        count += kv_count;
        let (next, kv_acc_count) =
            replace_kv_literal_cow(&self.json_kv_account, cow, REDACTED_ACCOUNT);
        cow = next;
        count += kv_acc_count;
        let (next, inline_count) = replace_inline_secret_cow(&self.inline_kv_secret, cow);
        cow = next;
        count += inline_count;
        (cow, count)
    }

    /// Redact a path for display while retaining relative rollout directory context.
    pub fn redact_path_display(&self, path: &str) -> (String, u64) {
        if looks_absolute_path(path) {
            let masked = mask_absolute_path(path);
            let (redacted, extra) = self.redact_str(&masked);
            return (redacted, 1 + extra);
        }
        self.redact_str(path)
    }

    /// Redact a display path without propagating regex initialization failures.
    pub fn redact_path_display_lossy(path: &str) -> String {
        Self::shared()
            .map(|redactor| redactor.redact_path_display(path).0)
            .unwrap_or_else(|_| "<path>".to_owned())
    }

    /// Redact diagnostic messages and warnings so emails, tokens, UUIDs, and paths stay masked.
    pub fn redact_diagnostic_text(text: &str) -> String {
        Self::shared()
            .map(|redactor| {
                if looks_absolute_path(text) {
                    redactor.redact_path_display(text).0
                } else {
                    redactor.redact_str(text).0
                }
            })
            .unwrap_or_else(|_| "<redacted>".to_owned())
    }

    /// Redact every field of one sub-agent link.
    pub fn redact_subagent_link(&self, link: &SubagentLink) -> (SubagentLink, u64) {
        let (session_id, mut count) = self.redact_envelope_id(&link.session_id);
        let (parent_session_id, added) = self.redact_envelope_id(&link.parent_session_id);
        count += added;
        let (spawn_event_id, added) = link
            .spawn_event_id
            .as_deref()
            .map(|item| {
                let (redacted, c) = self.redact_envelope_id(item);
                (Some(redacted), c)
            })
            .unwrap_or((None, 0));
        count += added;
        let (title, added) = self.redact_optional(&link.title);
        count += added;
        (
            SubagentLink {
                session_id,
                parent_session_id,
                spawn_event_id,
                title,
                status: link.status,
            },
            count,
        )
    }

    /// Redact an entire session detail page and optionally truncate oversized preview strings.
    pub fn redact_detail_page(
        &self,
        mut page: SessionDetailPage,
        preview_string_limit: Option<usize>,
    ) -> (SessionDetailPage, u64) {
        let (summary, mut count) = self.redact_summary(&page.summary);
        page.summary = summary;
        let mut events = Vec::with_capacity(page.events.len());
        for event in &page.events {
            let (mut redacted, added) = self.redact_event(event);
            count += added;
            if let Some(limit) = preview_string_limit {
                cap_json_preview(&mut redacted.data, limit);
                cap_json_preview(&mut redacted.extensions, limit);
            }
            events.push(redacted);
        }
        page.events = events;
        let mut subagents = Vec::with_capacity(page.subagents.len());
        for link in &page.subagents {
            let (redacted, added) = self.redact_subagent_link(link);
            count += added;
            subagents.push(redacted);
        }
        page.subagents = subagents;
        (page, count)
    }

    /// Recursively redact JSON. Exemptions are accepted only at exact
    /// structural envelope positions and are disabled below tool/model blobs.
    pub fn redact_json(&self, val: &Value, protocol_path: &[&str]) -> (Value, u64) {
        let path = protocol_path
            .iter()
            .map(|segment| (*segment).to_owned())
            .collect::<Vec<_>>();
        self.redact_json_inner(val, &path)
    }

    /// Redact every user-visible field of a canonical event.
    pub fn redact_event(&self, ev: &CanonicalEvent) -> (CanonicalEvent, u64) {
        let (id, mut count) = self.redact_envelope_id(&ev.id);
        let (session_id, added) = self.redact_envelope_id(&ev.session_id);
        count += added;
        let (turn_id, added) = ev
            .turn_id
            .as_deref()
            .map(|item| {
                let (redacted, c) = self.redact_envelope_id(item);
                (Some(redacted), c)
            })
            .unwrap_or((None, 0));
        count += added;
        let (timestamp, added) = self.redact_optional(&ev.timestamp);
        count += added;
        let (kind, added) = self.redact_str(&ev.kind);
        count += added;
        let (record_type, added) = self.redact_optional(&ev.record_type);
        count += added;
        let (payload_type, added) = self.redact_optional(&ev.payload_type);
        count += added;
        let (actor, added) = self.redact_str(&ev.actor);
        count += added;
        let (tool_name, added) = self.redact_optional(&ev.tool_name);
        count += added;
        let (summary, added) = self.redact_str(&ev.summary);
        count += added;
        let (source_file, added) = self.redact_path_display(&ev.source.file);
        count += added;
        let source = SourceLocation {
            file: source_file,
            line: ev.source.line,
            byte_offset: ev.source.byte_offset,
        };
        let (compatibility_reason, added) = self.redact_optional(&ev.compatibility_reason);
        count += added;
        let (data, added) = self.redact_json(&ev.data, &["data"]);
        count += added;
        let (extensions, added) = self.redact_json(&ev.extensions, &["extensions"]);
        count += added;
        let (raw, added) = self.redact_json(&ev.raw, &["raw"]);
        count += added;

        (
            CanonicalEvent {
                id,
                session_id,
                turn_id,
                ordinal: ev.ordinal,
                timestamp,
                kind,
                record_type,
                payload_type,
                actor,
                status: ev.status,
                tool_name,
                summary,
                source,
                compatibility: ev.compatibility,
                compatibility_reason,
                data,
                extensions,
                raw,
            },
            count,
        )
    }

    /// Redact every user-visible field of a search hit, including metadata fields.
    pub fn redact_search_hit(&self, hit: &SearchHit) -> SearchHit {
        SearchHit {
            session_id: self.redact_envelope_id(&hit.session_id).0,
            event_id: self.redact_envelope_id(&hit.event_id).0,
            ordinal: hit.ordinal,
            timestamp: self.redact_optional(&hit.timestamp).0,
            actor: self.redact_str(&hit.actor).0,
            kind: self.redact_str(&hit.kind).0,
            snippet: self.redact_str(&hit.snippet).0,
            source: SourceLocation {
                file: self.redact_path_display(&hit.source.file).0,
                line: hit.source.line,
                byte_offset: hit.source.byte_offset,
            },
            compatibility: hit.compatibility,
        }
    }

    /// Redact the display fields of a session summary.
    pub fn redact_summary(&self, summary: &SessionSummary) -> (SessionSummary, u64) {
        let (id, mut count) = self.redact_envelope_id(&summary.id);
        let (title, added) = self.redact_str(&summary.title);
        count += added;
        let (cwd_display, added) = self.redact_path_display(&summary.cwd_display);
        count += added;
        let (model, added) = self.redact_optional(&summary.model);
        count += added;
        let (started_at, added) = self.redact_optional(&summary.started_at);
        count += added;
        let (updated_at, added) = self.redact_optional(&summary.updated_at);
        count += added;
        let (source_file, added) = self.redact_path_display(&summary.source_file);
        count += added;

        (
            SessionSummary {
                id,
                title,
                cwd_display,
                model,
                status: summary.status,
                started_at,
                updated_at,
                event_count: summary.event_count,
                tool_calls: summary.tool_calls,
                errors: summary.errors,
                token_total: summary.token_total,
                token_input: summary.token_input,
                token_output: summary.token_output,
                source_file,
                compatibility: summary.compatibility,
            },
            count,
        )
    }

    fn redact_optional(&self, value: &Option<String>) -> (Option<String>, u64) {
        value
            .as_deref()
            .map(|item| {
                let (redacted, count) = self.redact_str(item);
                (Some(redacted), count)
            })
            .unwrap_or_else(|| (None, 0))
    }

    fn redact_json_inner(&self, value: &Value, path: &[String]) -> (Value, u64) {
        match value {
            Value::Null | Value::Bool(_) | Value::Number(_) => (value.clone(), 0),
            Value::String(text) => {
                if is_safe_session_id(path) && is_clean_uuid(text) {
                    return (value.clone(), 0);
                }
                if is_safe_source_file(path) {
                    let (redacted, count) = self.redact_path_display(text);
                    return (Value::String(redacted), count);
                }
                let trimmed = text.trim_start();
                if trimmed.starts_with('{') || trimmed.starts_with('[') {
                    if let Ok(parsed) = serde_json::from_str::<Value>(text) {
                        if matches!(parsed, Value::Object(_) | Value::Array(_)) {
                            let (redacted_nested, added) = self.redact_json_inner(&parsed, path);
                            if let Ok(serialized) = serde_json::to_string(&redacted_nested) {
                                return (Value::String(serialized), added);
                            }
                        }
                    }
                }
                let (redacted, count) = self.redact_str(text);
                (Value::String(redacted), count)
            }
            Value::Array(items) => {
                let mut count = 0;
                let redacted = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        let mut child_path = path.to_vec();
                        child_path.push(index.to_string());
                        let (value, added) = self.redact_json_inner(item, &child_path);
                        count += added;
                        value
                    })
                    .collect();
                (Value::Array(redacted), count)
            }
            Value::Object(object) => {
                let mut count = 0;
                let mut redacted = Map::with_capacity(object.len());
                for (key, item) in object {
                    let mut child_path = path.to_vec();
                    child_path.push(key.clone());
                    if is_account_key(key) {
                        redacted.insert(key.clone(), Value::String(REDACTED_ACCOUNT.to_owned()));
                        if item.as_str() != Some(REDACTED_ACCOUNT) {
                            count += 1;
                        }
                    } else if is_secret_key(key) {
                        redacted.insert(key.clone(), Value::String(REDACTED.to_owned()));
                        if item.as_str() != Some(REDACTED) {
                            count += 1;
                        }
                    } else {
                        let (value, added) = self.redact_json_inner(item, &child_path);
                        redacted.insert(key.clone(), value);
                        count += added;
                    }
                }
                (Value::Object(redacted), count)
            }
        }
    }
}

fn compile_pattern(pattern: &str, name: &str) -> Result<Regex, CoreError> {
    Regex::new(pattern)
        .map_err(|error| CoreError::redaction_failed(format!("invalid {name} pattern: {error}")))
}

fn replace_literal_cow<'a>(
    regex: &Regex,
    input: Cow<'a, str>,
    replacement: &str,
) -> (Cow<'a, str>, u64) {
    if !regex.is_match(input.as_ref()) {
        return (input, 0);
    }
    let mut count = 0_u64;
    let replaced = regex
        .replace_all(input.as_ref(), |_: &Captures<'_>| {
            count += 1;
            replacement
        })
        .into_owned();
    (Cow::Owned(replaced), count)
}

fn replace_accounts_cow<'a>(regex: &Regex, input: Cow<'a, str>) -> (Cow<'a, str>, u64) {
    if !regex.is_match(input.as_ref()) {
        return (input, 0);
    }
    let mut count = 0_u64;
    let output = regex
        .replace_all(input.as_ref(), |captures: &Captures<'_>| {
            let found = captures.get(0).map(|m| m.as_str()).unwrap_or_default();
            if found.eq_ignore_ascii_case("user_home") {
                found.to_owned()
            } else {
                count += 1;
                REDACTED_ACCOUNT.to_owned()
            }
        })
        .into_owned();
    (Cow::Owned(output), count)
}

fn replace_kv_literal_cow<'a>(
    regex: &Regex,
    input: Cow<'a, str>,
    mask: &str,
) -> (Cow<'a, str>, u64) {
    if !regex.is_match(input.as_ref()) {
        return (input, 0);
    }
    let mut count = 0_u64;
    let output = regex
        .replace_all(input.as_ref(), |captures: &Captures<'_>| {
            let prefix = captures.get(1).map(|m| m.as_str()).unwrap_or_default();
            let existing = captures.get(2).map(|m| m.as_str()).unwrap_or_default();
            let suffix = captures.get(3).map(|m| m.as_str()).unwrap_or_default();
            if existing == mask {
                captures
                    .get(0)
                    .map(|m| m.as_str())
                    .unwrap_or_default()
                    .to_owned()
            } else {
                count += 1;
                format!("{prefix}{mask}{suffix}")
            }
        })
        .into_owned();
    (Cow::Owned(output), count)
}

fn replace_inline_secret_cow<'a>(regex: &Regex, input: Cow<'a, str>) -> (Cow<'a, str>, u64) {
    if !regex.is_match(input.as_ref()) {
        return (input, 0);
    }
    let mut count = 0_u64;
    let output = regex
        .replace_all(input.as_ref(), |captures: &Captures<'_>| {
            let prefix = captures.get(1).map(|m| m.as_str()).unwrap_or_default();
            let existing = captures.get(2).map(|m| m.as_str()).unwrap_or_default();
            if existing == REDACTED {
                captures
                    .get(0)
                    .map(|m| m.as_str())
                    .unwrap_or_default()
                    .to_owned()
            } else {
                count += 1;
                format!("{prefix}{REDACTED}")
            }
        })
        .into_owned();
    (Cow::Owned(output), count)
}

fn replace_paths_cow<'a>(regex: &Regex, input: Cow<'a, str>) -> (Cow<'a, str>, u64) {
    if !regex.is_match(input.as_ref()) {
        return (input, 0);
    }
    let mut count = 0_u64;
    let output = regex
        .replace_all(input.as_ref(), |captures: &Captures<'_>| {
            if let Some(found) = captures.get(0) {
                count += 1;
                mask_absolute_path(found.as_str())
            } else {
                String::new()
            }
        })
        .into_owned();
    (Cow::Owned(output), count)
}

fn normalized_key(key: &str) -> String {
    key.chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_secret_key(key: &str) -> bool {
    let key = normalized_key(key);
    matches!(
        key.as_str(),
        "apikey"
            | "accesstoken"
            | "refreshtoken"
            | "authorization"
            | "password"
            | "secret"
            | "cookie"
            | "sessiontoken"
            | "clientsecret"
    ) || key.contains("secret")
        || key.ends_with("token")
}

fn is_account_key(key: &str) -> bool {
    let key = normalized_key(key);
    matches!(
        key.as_str(),
        "account" | "accountid" | "userid" | "username" | "login" | "email"
    )
}

fn is_safe_session_id(path: &[String]) -> bool {
    path.len() == 2
        && path[0] == "session_meta"
        && path[1] == "id"
        && path.iter().all(|segment| !is_untrusted_segment(segment))
}

fn is_safe_source_file(path: &[String]) -> bool {
    path.len() == 2 && path[0] == "source" && path[1] == "file"
}

fn is_untrusted_segment(segment: &str) -> bool {
    matches!(
        segment.to_ascii_lowercase().as_str(),
        "data"
            | "raw"
            | "extensions"
            | "output"
            | "model_output"
            | "response_item"
            | "function_call"
            | "custom_tool_call"
            | "arguments"
            | "input"
    )
}

fn is_clean_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    bytes.iter().enumerate().all(|(index, byte)| match index {
        8 | 13 | 18 | 23 => *byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    })
}

fn looks_absolute_path(value: &str) -> bool {
    let bytes = value.as_bytes();
    if value.starts_with('/') || value.starts_with("\\\\") {
        return true;
    }
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

fn mask_absolute_path(path: &str) -> String {
    let trimmed = trim_path_punctuation(path);
    let segments = trimmed
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    if segments.is_empty() {
        return "…".to_owned();
    }

    let lower = segments
        .iter()
        .map(|segment| segment.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let (prefix, tail_start) = lower
        .iter()
        .position(|segment| segment == "users" || segment == "home")
        .map(|index| ("<USER_HOME>", (index + 2).min(segments.len())))
        .unwrap_or(("…", segments.len().saturating_sub(3)));
    let tail = &segments[tail_start..];
    let tail = if tail.len() > 3 {
        &tail[tail.len() - 3..]
    } else {
        tail
    };
    if tail.is_empty() {
        prefix.to_owned()
    } else {
        format!("{prefix}/{}", tail.join("/"))
    }
}

fn trim_path_punctuation(value: &str) -> &str {
    value.trim_end_matches(['.', ',', ';', ')', ']', '}', '\'', '"'])
}

/// Truncate long strings inside JSON values for paginated preview responses while leaving
/// stored raw payloads intact for lazy full retrieval.
pub fn cap_json_preview(value: &mut Value, max_chars: usize) {
    match value {
        Value::String(text) => {
            if let Some((cutoff, _)) = text.char_indices().nth(max_chars) {
                let remaining = text.chars().count().saturating_sub(max_chars);
                text.truncate(cutoff);
                text.push_str(&format!(
                    "\n… [truncated {remaining} chars; open Raw JSON for full event]"
                ));
            }
        }
        Value::Array(items) => {
            for item in items {
                cap_json_preview(item, max_chars);
            }
        }
        Value::Object(map) => {
            for entry in map.values_mut() {
                cap_json_preview(entry, max_chars);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Compute a standard SHA-256 lowercase hexadecimal digest without external dependencies.
pub fn sha256_hex(bytes: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = bytes.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (idx, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[idx] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for idx in 16..64 {
            let s0 =
                w[idx - 15].rotate_right(7) ^ w[idx - 15].rotate_right(18) ^ (w[idx - 15] >> 3);
            let s1 = w[idx - 2].rotate_right(17) ^ w[idx - 2].rotate_right(19) ^ (w[idx - 2] >> 10);
            w[idx] = w[idx - 16]
                .wrapping_add(s0)
                .wrapping_add(w[idx - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for idx in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[idx])
                .wrapping_add(w[idx]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}
