//! Protocol-position-scoped secret and path redaction engine.

use std::borrow::Cow;
use std::sync::OnceLock;

use regex::{Captures, Regex};
use serde_json::{Map, Value};

use crate::error::CoreError;
use crate::model::{CanonicalEvent, SessionSummary, SourceLocation};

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
    /// preserving standard UUIDs needed for session correlation unless they
    /// contain secrets, credentials, or local paths.
    pub fn redact_envelope_id(&self, value: &str) -> (String, u64) {
        if is_clean_uuid(value) {
            return (value.to_owned(), 0);
        }
        self.redact_str_without_uuid(value)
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

    fn redact_str_without_uuid(&self, input: &str) -> (String, u64) {
        let (cow, count) = self.redact_cow_without_uuid(Cow::Borrowed(input));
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

    /// Redact a path for display while retaining a small amount of context.
    pub fn redact_path_display(&self, path: &str) -> (String, u64) {
        if looks_absolute_path(path) {
            (mask_absolute_path(path), 1)
        } else {
            (path.to_owned(), 0)
        }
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
                if is_safe_session_id(path) {
                    return (value.clone(), 0);
                }
                if is_safe_source_file(path) && !looks_absolute_path(text) {
                    return (value.clone(), 0);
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
