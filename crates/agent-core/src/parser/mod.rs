//! Streaming, versioned Codex JSONL and Zstandard rollout parser.
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::discovery::open_confined_regular_file;
use crate::error::CoreError;
use crate::model::{
    CanonicalEvent, CompatibilityStatus, EventStatus, SessionSourceAdapter, SessionStatus,
    SessionSummary, SourceLocation, SubagentLink,
};

pub const CODEX_PARSER_VERSION: &str = "codex-v1";
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;
const MAX_SNIPPET_CHARS: usize = 4096;

/// Dual 64-bit byte-domain digest computed directly over consumed source bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefixDigest {
    pub compressed: bool,
    pub bytes_hashed: u64,
    pub h1: u64,
    pub h2: u64,
}

impl PrefixDigest {
    pub fn new(compressed: bool) -> Self {
        Self {
            compressed,
            bytes_hashed: 0,
            h1: 0xcbf29ce484222325,
            h2: 0x9e3779b97f4a7c15,
        }
    }

    pub fn update(&mut self, chunk: &[u8]) {
        for &byte in chunk {
            self.h1 ^= u64::from(byte);
            self.h1 = self.h1.wrapping_mul(0x100000001b3);
            self.h2 = (self.h2 ^ u64::from(byte).wrapping_mul(0xbf58476d1ce4e5b9))
                .rotate_left(13)
                .wrapping_mul(0x94d049bb133111eb);
        }
        self.bytes_hashed += chunk.len() as u64;
    }

    pub fn encode(self) -> String {
        let domain = if self.compressed { "zst" } else { "raw" };
        format!(
            "{}:{}:{:016x}:{:016x}",
            domain, self.bytes_hashed, self.h1, self.h2
        )
    }

    pub fn decode(raw: &str) -> Option<Self> {
        let mut parts = raw.split(':');
        let domain = parts.next()?;
        let compressed = match domain {
            "raw" => false,
            "zst" => true,
            _ => return None,
        };
        let bytes_hashed = parts.next()?.parse::<u64>().ok()?;
        let h1 = u64::from_str_radix(parts.next()?, 16).ok()?;
        let h2 = u64::from_str_radix(parts.next()?, 16).ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            compressed,
            bytes_hashed,
            h1,
            h2,
        })
    }
}

struct SharedFileDigest {
    state: Arc<Mutex<PrefixDigest>>,
    file: File,
}

impl Read for SharedFileDigest {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.file.read(buf)?;
        if read > 0 {
            if let Ok(mut guard) = self.state.lock() {
                guard.update(&buf[..read]);
            }
        }
        Ok(read)
    }
}

/// Hash `0..target_limit` from a confined regular file (raw or zst compressed domain).
pub fn compute_file_prefix_digest(
    path: &Path,
    confined_root: Option<&Path>,
    compressed: bool,
    target_limit: u64,
) -> Option<PrefixDigest> {
    let mut file = open_confined_regular_file(path, confined_root).ok()?;
    let mut state = PrefixDigest::new(compressed);
    let mut remaining = target_limit;
    let mut buffer = [0u8; 65_536];
    while remaining > 0 {
        let wanted = (remaining as usize).min(buffer.len());
        let read = file.read(&mut buffer[..wanted]).ok()?;
        if read == 0 {
            return None;
        }
        state.update(&buffer[..read]);
        remaining -= read as u64;
    }
    Some(state)
}

#[derive(Debug, Clone, Copy, Default)]
struct TokenTotals {
    input: Option<u64>,
    output: Option<u64>,
    total: Option<u64>,
}

impl TokenTotals {
    fn add(&mut self, other: Self) {
        add_optional(&mut self.input, other.input);
        add_optional(&mut self.output, other.output);
        add_optional(&mut self.total, other.total);
    }

    fn replace_present(&mut self, other: Self) {
        if other.input.is_some() {
            self.input = other.input;
        }
        if other.output.is_some() {
            self.output = other.output;
        }
        if other.total.is_some() {
            self.total = other.total;
        }
    }

    fn has_values(self) -> bool {
        self.input.is_some() || self.output.is_some() || self.total.is_some()
    }
}

fn add_optional(target: &mut Option<u64>, value: Option<u64>) {
    if let Some(value) = value {
        *target = Some(target.unwrap_or(0).saturating_add(value));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRolloutBatch {
    pub session_id: String,
    pub summary: SessionSummary,
    pub events: Vec<CanonicalEvent>,
    pub subagents: Vec<SubagentLink>,
    pub next_byte_offset: u64,
    pub next_line_number: u64,
    pub pending_partial: Option<String>,
    pub warnings: Vec<String>,
    pub prefix_digest: Option<PrefixDigest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionIndexHint {
    pub session_id: String,
    pub rollout_path: Option<String>,
    pub title: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub cwd: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CodexAdapter;

impl SessionSourceAdapter for CodexAdapter {
    fn adapter_id(&self) -> &'static str {
        "codex"
    }
    fn parser_version(&self) -> &'static str {
        CODEX_PARSER_VERSION
    }
}

/// Parse a rollout for a batch consumer. A final unterminated JSON line is accepted as a record.
pub fn parse_rollout_file(
    path: &Path,
    relative_file: &str,
) -> Result<ParsedRolloutBatch, CoreError> {
    parse_internal(path, relative_file, None, 0, 0, 0, true)
}

/// Parse complete newline-terminated records after `start_byte_offset`, yielding bounded chunks.
#[allow(clippy::too_many_arguments)]
pub fn parse_rollout_incremental_chunked<F>(
    path: &Path,
    relative_file: &str,
    initial_session_id: Option<&str>,
    start_byte_offset: u64,
    start_line: u64,
    start_ordinal: u64,
    allow_eof_without_newline: bool,
    chunk_size: usize,
    on_chunk: F,
) -> Result<(), CoreError>
where
    F: FnMut(ParsedRolloutBatch) -> Result<(), CoreError>,
{
    parse_rollout_incremental_chunked_confined(
        path,
        None,
        None,
        relative_file,
        initial_session_id,
        start_byte_offset,
        start_line,
        start_ordinal,
        allow_eof_without_newline,
        chunk_size,
        on_chunk,
    )
}

/// Parse complete newline-terminated records with root symlink confinement and inline byte-digest computation.
#[allow(clippy::too_many_arguments)]
pub fn parse_rollout_incremental_chunked_confined<F>(
    path: &Path,
    confined_root: Option<&Path>,
    initial_digest: Option<PrefixDigest>,
    relative_file: &str,
    initial_session_id: Option<&str>,
    start_byte_offset: u64,
    start_line: u64,
    start_ordinal: u64,
    allow_eof_without_newline: bool,
    chunk_size: usize,
    mut on_chunk: F,
) -> Result<(), CoreError>
where
    F: FnMut(ParsedRolloutBatch) -> Result<(), CoreError>,
{
    parse_internal_chunked(
        path,
        confined_root,
        initial_digest,
        relative_file,
        initial_session_id,
        start_byte_offset,
        start_line,
        start_ordinal,
        allow_eof_without_newline,
        chunk_size,
        &mut on_chunk,
    )
}

/// Parse complete newline-terminated records after `start_byte_offset`.
/// A trailing partial line is returned in `pending_partial` and is not advanced.
pub fn parse_rollout_incremental(
    path: &Path,
    relative_file: &str,
    start_byte_offset: u64,
    start_line: u64,
    start_ordinal: u64,
) -> Result<ParsedRolloutBatch, CoreError> {
    parse_rollout_incremental_with_session(
        path,
        relative_file,
        None,
        start_byte_offset,
        start_line,
        start_ordinal,
    )
}

/// Parse an incremental suffix while retaining the session identifier from an earlier batch.
pub fn parse_rollout_incremental_with_session(
    path: &Path,
    relative_file: &str,
    initial_session_id: Option<&str>,
    start_byte_offset: u64,
    start_line: u64,
    start_ordinal: u64,
) -> Result<ParsedRolloutBatch, CoreError> {
    parse_internal(
        path,
        relative_file,
        initial_session_id,
        start_byte_offset,
        start_line,
        start_ordinal,
        false,
    )
}

pub fn read_session_index_hints(
    path: &Path,
) -> Result<HashMap<String, SessionIndexHint>, CoreError> {
    read_session_index_hints_confined(path, None)
}

/// Read session index hints after verifying the index file is a non-symlink confined inside `confined_root`.
pub fn read_session_index_hints_confined(
    path: &Path,
    confined_root: Option<&Path>,
) -> Result<HashMap<String, SessionIndexHint>, CoreError> {
    let file = open_confined_regular_file(path, confined_root)?;
    let mut reader = BufReader::new(file);
    let mut output = HashMap::new();
    let mut line = Vec::new();
    loop {
        let count = reader
            .read_until(b'\n', &mut line)
            .map_err(|e| CoreError::io("read", path, e))?;
        if count == 0 {
            break;
        }
        let text = String::from_utf8_lossy(&line);
        if let Ok(Value::Object(obj)) =
            serde_json::from_str::<Value>(text.trim_end_matches(['\r', '\n']))
        {
            let metadata = obj
                .get("payload")
                .and_then(Value::as_object)
                .unwrap_or(&obj);
            let session_id = metadata
                .get("session_id")
                .or_else(|| metadata.get("id"))
                .or_else(|| metadata.get("thread_id"))
                .and_then(Value::as_str);
            if let Some(session_id) = session_id {
                let rollout_path = metadata
                    .get("rollout_path")
                    .or_else(|| metadata.get("rollout_file"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| {
                        metadata
                            .get("rollout")
                            .and_then(Value::as_object)
                            .and_then(|rollout| {
                                rollout
                                    .get("path")
                                    .or_else(|| rollout.get("rollout_path"))
                                    .and_then(Value::as_str)
                            })
                            .map(str::to_owned)
                    });
                output.insert(
                    session_id.to_owned(),
                    SessionIndexHint {
                        session_id: session_id.to_owned(),
                        rollout_path,
                        title: metadata
                            .get("title")
                            .or_else(|| metadata.get("thread_name"))
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        created_at: metadata
                            .get("created_at")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        updated_at: metadata
                            .get("updated_at")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        cwd: metadata
                            .get("cwd")
                            .or_else(|| metadata.get("workdir"))
                            .or_else(|| metadata.get("working_directory"))
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    },
                );
            }
        }
        line.clear();
    }
    Ok(output)
}

fn parse_internal(
    path: &Path,
    relative_file: &str,
    initial_session_id: Option<&str>,
    start_byte_offset: u64,
    start_line: u64,
    start_ordinal: u64,
    allow_eof_without_newline: bool,
) -> Result<ParsedRolloutBatch, CoreError> {
    let mut final_batch = None;
    parse_internal_chunked(
        path,
        None,
        None,
        relative_file,
        initial_session_id,
        start_byte_offset,
        start_line,
        start_ordinal,
        allow_eof_without_newline,
        usize::MAX,
        &mut |batch| {
            final_batch = Some(batch);
            Ok(())
        },
    )?;
    final_batch.ok_or_else(|| CoreError::invalid_argument("chunked rollout yielded no batch"))
}

#[allow(clippy::too_many_arguments)]
fn parse_internal_chunked(
    path: &Path,
    confined_root: Option<&Path>,
    initial_digest: Option<PrefixDigest>,
    relative_file: &str,
    initial_session_id: Option<&str>,
    start_byte_offset: u64,
    start_line: u64,
    start_ordinal: u64,
    allow_eof_without_newline: bool,
    chunk_size: usize,
    on_chunk: &mut dyn FnMut(ParsedRolloutBatch) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    let compressed = path.extension().and_then(|e| e.to_str()) == Some("zst");
    if compressed {
        let mut file = open_confined_regular_file(path, confined_root)?;
        {
            // Verify full compressed stream integrity in O(1) memory before committing any chunk.
            let mut validator = zstd::stream::Decoder::new(BufReader::new(&mut file))
                .map_err(|e| CoreError::compression(e.to_string()))?;
            std::io::copy(&mut validator, &mut std::io::sink())
                .map_err(|e| CoreError::compression(e.to_string()))?;
        }
        file.seek(SeekFrom::Start(0))
            .map_err(|e| CoreError::io("seek", path, e))?;
        let shared_digest = Arc::new(Mutex::new(PrefixDigest::new(true)));
        let hashing_reader = SharedFileDigest {
            state: Arc::clone(&shared_digest),
            file,
        };
        let decoder = zstd::stream::Decoder::new(BufReader::new(hashing_reader))
            .map_err(|e| CoreError::compression(e.to_string()))?;
        let reader = BufReader::new(decoder);
        parse_reader_chunked(
            reader,
            path,
            relative_file,
            initial_session_id,
            0,
            0,
            start_ordinal,
            allow_eof_without_newline,
            chunk_size,
            None,
            Some(&shared_digest),
            on_chunk,
        )
    } else {
        let mut file = open_confined_regular_file(path, confined_root)?;
        file.seek(SeekFrom::Start(start_byte_offset))
            .map_err(|e| CoreError::io("seek", path, e))?;
        let reader = BufReader::new(file);
        let digest = initial_digest
            .filter(|d| !d.compressed && d.bytes_hashed == start_byte_offset)
            .unwrap_or_else(|| PrefixDigest::new(false));
        parse_reader_chunked(
            reader,
            path,
            relative_file,
            initial_session_id,
            start_byte_offset,
            start_line,
            start_ordinal,
            allow_eof_without_newline,
            chunk_size,
            Some(digest),
            None,
            on_chunk,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_reader_chunked<R: BufRead>(
    mut reader: R,
    path: &Path,
    relative_file: &str,
    initial_session_id: Option<&str>,
    mut byte_offset: u64,
    start_line: u64,
    start_ordinal: u64,
    allow_eof_without_newline: bool,
    chunk_size: usize,
    mut raw_digest: Option<PrefixDigest>,
    zst_digest: Option<&Arc<Mutex<PrefixDigest>>>,
    on_chunk: &mut dyn FnMut(ParsedRolloutBatch) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    let effective_chunk_size = chunk_size.max(1);
    let mut events = Vec::with_capacity(effective_chunk_size.min(4096));
    let mut warnings = Vec::new();
    let mut subagents = Vec::new();
    let fallback_session_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown-session")
        .to_owned();
    let mut session_id = initial_session_id
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| fallback_session_id.clone());
    let mut title = String::new();
    let mut cwd = String::new();
    let mut model = None;
    let mut started_at = None;
    let mut updated_at = None;
    let mut status = SessionStatus::Unknown;
    let mut errors = 0_u64;
    let mut tool_calls = 0_u64;
    let mut compatibility = CompatibilityStatus::Supported;
    let mut token_usage_sum = TokenTotals::default();
    let mut token_count_sum = TokenTotals::default();
    let mut usage_records = 0_u64;
    let mut total_events = 0_u64;
    let mut line_number = start_line;
    let mut pending_partial = None;
    let mut emitted_any = false;
    let mut buffer = Vec::new();

    #[allow(clippy::too_many_arguments)]
    fn build_chunk_batch(
        session_id: &str,
        fallback_session_id: &str,
        title: &str,
        cwd: &str,
        model: &Option<String>,
        status: SessionStatus,
        started_at: &Option<String>,
        updated_at: &Option<String>,
        total_events: u64,
        tool_calls: u64,
        errors: u64,
        usage_records: u64,
        token_usage_sum: TokenTotals,
        token_count_sum: TokenTotals,
        relative_file: &str,
        compatibility: CompatibilityStatus,
        events: Vec<CanonicalEvent>,
        subagents: Vec<SubagentLink>,
        byte_offset: u64,
        line_number: u64,
        pending_partial: Option<String>,
        warnings: Vec<String>,
        prefix_digest: Option<PrefixDigest>,
    ) -> ParsedRolloutBatch {
        let resolved_id = if session_id.is_empty() {
            fallback_session_id.to_owned()
        } else {
            session_id.to_owned()
        };
        let resolved_title = if title.is_empty() {
            resolved_id.clone()
        } else {
            title.to_owned()
        };
        let token_totals = if usage_records > 0 {
            token_usage_sum
        } else {
            token_count_sum
        };
        let token_input = token_totals.input;
        let token_output = token_totals.output;
        let token_total = token_totals.total.or_else(|| {
            token_input
                .zip(token_output)
                .map(|(input, output)| input.saturating_add(output))
        });
        let summary = SessionSummary {
            id: resolved_id.clone(),
            title: resolved_title,
            cwd_display: cwd.to_owned(),
            model: model.clone(),
            status,
            started_at: started_at.clone(),
            updated_at: updated_at.clone(),
            event_count: total_events,
            tool_calls,
            errors,
            token_total,
            token_input,
            token_output,
            source_file: relative_file.to_owned(),
            compatibility,
        };
        ParsedRolloutBatch {
            session_id: resolved_id,
            summary,
            events,
            subagents,
            next_byte_offset: byte_offset,
            next_line_number: line_number,
            pending_partial,
            warnings,
            prefix_digest,
        }
    }

    loop {
        let saved_digest = raw_digest;
        let (count, has_newline, too_long) =
            read_bounded_line(&mut reader, &mut buffer, raw_digest.as_mut())
                .map_err(|e| CoreError::io("read", path, e))?;
        if count == 0 {
            break;
        }
        if !has_newline && !allow_eof_without_newline {
            raw_digest = saved_digest;
            pending_partial = Some(safe_text(&buffer));
            break;
        }
        if events.len() >= effective_chunk_size {
            let chunk_digest = if zst_digest.is_some() {
                None
            } else {
                saved_digest
            };
            let batch = build_chunk_batch(
                &session_id,
                &fallback_session_id,
                &title,
                &cwd,
                &model,
                status,
                &started_at,
                &updated_at,
                total_events,
                tool_calls,
                errors,
                usage_records,
                token_usage_sum,
                token_count_sum,
                relative_file,
                compatibility,
                std::mem::take(&mut events),
                subagents.clone(),
                byte_offset,
                line_number,
                None,
                std::mem::take(&mut warnings),
                chunk_digest,
            );
            on_chunk(batch)?;
            emitted_any = true;
        }
        let line_start = byte_offset;
        byte_offset = byte_offset.saturating_add(count as u64);
        line_number = line_number.saturating_add(1);
        let ordinal = start_ordinal + total_events;
        let event = if too_long {
            warnings.push(format!("line {} exceeds maximum size", line_number));
            parse_error_event(
                relative_file,
                line_number,
                line_start,
                ordinal,
                "line exceeds maximum size",
                &buffer,
                &session_id,
            )
        } else {
            let bytes = buffer.strip_suffix(b"\n").unwrap_or(&buffer);
            let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
            match std::str::from_utf8(bytes)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
            {
                Some(Value::Object(record)) => normalize_record(
                    record,
                    relative_file,
                    line_number,
                    line_start,
                    ordinal,
                    &mut session_id,
                    &mut title,
                    &mut cwd,
                    &mut model,
                    &mut started_at,
                    &mut updated_at,
                    &mut status,
                    &mut errors,
                    &mut tool_calls,
                    &mut compatibility,
                    &mut token_usage_sum,
                    &mut token_count_sum,
                    &mut usage_records,
                    &mut subagents,
                ),
                _ => parse_error_event(
                    relative_file,
                    line_number,
                    line_start,
                    ordinal,
                    "invalid UTF-8 or JSON",
                    &buffer,
                    &session_id,
                ),
            }
        };
        if event.compatibility == CompatibilityStatus::ParseError {
            errors = errors.saturating_add(1);
        }
        events.push(event);
        total_events = total_events.saturating_add(1);
        buffer.clear();
    }

    if !events.is_empty() || !emitted_any || pending_partial.is_some() {
        let final_digest = if let Some(shared) = zst_digest {
            let mut tail = [0u8; 256];
            loop {
                match reader.read(&mut tail) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(error) => {
                        return Err(CoreError::io("read compressed source trailer", path, error));
                    }
                }
            }
            shared.lock().ok().map(|guard| *guard)
        } else {
            raw_digest
        };
        let batch = build_chunk_batch(
            &session_id,
            &fallback_session_id,
            &title,
            &cwd,
            &model,
            status,
            &started_at,
            &updated_at,
            total_events,
            tool_calls,
            errors,
            usage_records,
            token_usage_sum,
            token_count_sum,
            relative_file,
            compatibility,
            events,
            subagents,
            byte_offset,
            line_number,
            pending_partial,
            warnings,
            final_digest,
        );
        on_chunk(batch)?;
    }

    Ok(())
}

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    output: &mut Vec<u8>,
    digest: Option<&mut PrefixDigest>,
) -> io::Result<(usize, bool, bool)> {
    output.clear();
    let mut consumed = 0usize;
    let mut has_newline = false;
    let mut too_long = false;
    let mut digest = digest;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            break;
        }
        let newline = available.iter().position(|b| *b == b'\n');
        let take = newline.map_or(available.len(), |i| i + 1);
        if let Some(ref mut d) = digest {
            d.update(&available[..take]);
        }
        if output.len() < MAX_LINE_BYTES {
            let keep = take.min(MAX_LINE_BYTES - output.len());
            output.extend_from_slice(&available[..keep]);
            if keep < take {
                too_long = true;
            }
        } else {
            too_long = true;
        }
        reader.consume(take);
        consumed += take;
        if newline.is_some() {
            has_newline = true;
            break;
        }
    }
    Ok((consumed, has_newline, too_long))
}

#[allow(clippy::too_many_arguments)]
fn normalize_record(
    record: Map<String, Value>,
    relative_file: &str,
    line: u64,
    offset: u64,
    ordinal: u64,
    session_id: &mut String,
    _title: &mut String,
    cwd: &mut String,
    model: &mut Option<String>,
    started_at: &mut Option<String>,
    updated_at: &mut Option<String>,
    status: &mut SessionStatus,
    errors: &mut u64,
    tool_calls: &mut u64,
    compatibility: &mut CompatibilityStatus,
    token_usage_sum: &mut TokenTotals,
    token_count_sum: &mut TokenTotals,
    usage_records: &mut u64,
    subagents: &mut Vec<SubagentLink>,
) -> CanonicalEvent {
    let raw = Value::Object(record.clone());
    let mut record_type = record
        .get("type")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut payload = record.get("payload").cloned().unwrap_or(Value::Null);
    if !record.contains_key("payload") {
        if let Some(type_name) = record_type.as_deref() {
            let legacy_record_type = legacy_record_type(type_name);
            let legacy_payload_type = legacy_payload_type(type_name);
            if legacy_record_type.is_some() || is_envelope_record_type(type_name) {
                let mut payload_map = record.clone();
                payload_map.remove("type");
                if let Some(payload_type) = legacy_payload_type {
                    payload_map.insert("type".to_owned(), Value::String(payload_type.to_owned()));
                }
                payload = Value::Object(payload_map);
                if let Some(envelope_type) = legacy_record_type {
                    record_type = Some(envelope_type.to_owned());
                }
            }
        }
    }
    let payload_obj_owned = payload.as_object().cloned();
    let payload_obj = payload_obj_owned.as_ref();
    let payload_type = payload_obj
        .and_then(|p| p.get("type"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let record_timestamp = record.get("timestamp").and_then(Value::as_str);
    if record_type.as_deref() == Some("session_meta") {
        if let Some(id) = payload_obj.and_then(|p| {
            p.get("session_id")
                .and_then(Value::as_str)
                .or_else(|| p.get("id").and_then(Value::as_str))
        }) {
            *session_id = id.to_owned();
        }
        *started_at = payload_obj
            .and_then(|p| {
                p.get("started_at")
                    .or_else(|| p.get("timestamp"))
                    .or_else(|| p.get("created_at"))
            })
            .and_then(Value::as_str)
            .or(record_timestamp)
            .map(str::to_owned);
        if cwd.is_empty() {
            *cwd = payload_obj
                .and_then(|p| p.get("cwd"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
        }
        if let Some(parent) = payload_obj
            .and_then(|p| p.get("parent_session_id"))
            .and_then(Value::as_str)
        {
            add_link(subagents, session_id, parent, None);
        }
        if model.is_none() {
            *model = payload_obj
                .and_then(|p| p.get("model").or_else(|| p.get("model_provider")))
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
    }
    if record_type.as_deref() == Some("turn_context") && cwd.is_empty() {
        *cwd = payload_obj
            .and_then(|p| p.get("cwd"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
    }
    let (actor, event_status, tool_name, summary, known, turn_id) =
        classify(record_type.as_deref(), payload_obj, payload_type.as_deref());
    if _title.is_empty()
        && payload_type.as_deref() == Some("message")
        && payload_obj
            .and_then(|p| p.get("role"))
            .and_then(Value::as_str)
            == Some("user")
    {
        if let Some(message_title) = message_text(payload_obj.and_then(|p| p.get("content"))) {
            *_title = message_title;
        }
    }
    let mut extensions = Map::new();
    for (key, value) in &record {
        if key != "type" && key != "payload" && key != "timestamp" {
            extensions.insert(key.clone(), value.clone());
        }
    }
    if let Some(p) = payload_obj {
        let known_fields = known_payload_fields(record_type.as_deref(), payload_type.as_deref());
        for (key, value) in p {
            if !known_fields.contains(key.as_str()) {
                extensions.insert(key.clone(), value.clone());
            }
        }
        if let Some(id) = p.get("session_id").and_then(Value::as_str) {
            if !session_id.is_empty() && id != session_id {
                add_link(subagents, id, session_id, None);
            }
        }
        if payload_type.as_deref() == Some("agent_message") {
            let child = p
                .get("child_session_id")
                .or_else(|| p.get("session_id"))
                .and_then(Value::as_str);
            let parent = p
                .get("parent_session_id")
                .and_then(Value::as_str)
                .or_else(|| (!session_id.is_empty()).then_some(session_id.as_str()));
            if let (Some(child), Some(parent)) = (child, parent) {
                add_link(
                    subagents,
                    child,
                    parent,
                    Some(format!("{}:{}", relative_file, line)),
                );
            }
        }
        if let Some(model_value) = p.get("model").and_then(Value::as_str) {
            *model = Some(model_value.to_owned());
        }
        if let Some(time) = p
            .get("timestamp")
            .or_else(|| p.get("created_at"))
            .and_then(Value::as_str)
            .or(record_timestamp)
        {
            *updated_at = Some(time.to_owned());
        }
        if record_type.as_deref() == Some("token_usage_record") {
            *usage_records += 1;
            add_tokens(p, token_usage_sum);
        }
        if record_type.as_deref() == Some("event_msg")
            && payload_type.as_deref() == Some("token_count")
        {
            add_token_count(p, token_count_sum);
        }
        if payload_type.as_deref() == Some("task_started")
            || matches!(
                p.get("status").and_then(Value::as_str),
                Some("active" | "streaming")
            )
        {
            *status = SessionStatus::Active;
        }
        if record_type.as_deref() == Some("event_msg")
            && payload_type.as_deref() == Some("task_complete")
        {
            *status = if event_status == EventStatus::Error {
                SessionStatus::Error
            } else {
                SessionStatus::Completed
            };
        }
        if event_status == EventStatus::Error {
            *errors = errors.saturating_add(1);
        }
    }
    if updated_at.is_none() {
        if let Some(time) = record_timestamp {
            *updated_at = Some(time.to_owned());
        }
    }
    if started_at.is_none() {
        if let Some(time) = record_timestamp {
            *started_at = Some(time.to_owned());
        }
    }
    if tool_name.is_some()
        && matches!(
            payload_type.as_deref(),
            Some("function_call") | Some("custom_tool_call")
        )
    {
        *tool_calls = tool_calls.saturating_add(1);
    }
    let event_compatibility = if !known {
        CompatibilityStatus::Unknown
    } else if payload_type.is_some()
        && !is_known_payload(record_type.as_deref(), payload_type.as_deref())
    {
        CompatibilityStatus::Partial
    } else {
        CompatibilityStatus::Supported
    };
    *compatibility = combine_compatibility(*compatibility, event_compatibility);
    let data = payload;
    let id = payload_obj
        .and_then(|p| p.get("id"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            matches!(
                payload_type.as_deref(),
                Some("function_call" | "custom_tool_call")
            )
            .then(|| {
                payload_obj
                    .and_then(|p| p.get("call_id"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .flatten()
        })
        .or_else(|| {
            matches!(
                payload_type.as_deref(),
                Some("function_call_output" | "custom_tool_call_output")
            )
            .then(|| {
                payload_obj
                    .and_then(|p| p.get("call_id"))
                    .and_then(Value::as_str)
                    .map(|call_id| format!("{}:output:{}", call_id, line))
            })
            .flatten()
        })
        .unwrap_or_else(|| {
            format!(
                "{}:{}",
                if session_id.is_empty() {
                    "unknown"
                } else {
                    session_id.as_str()
                },
                line
            )
        });
    CanonicalEvent {
        id,
        session_id: session_id.clone(),
        turn_id,
        ordinal,
        timestamp: payload_obj
            .and_then(|p| p.get("timestamp").or_else(|| p.get("created_at")))
            .and_then(Value::as_str)
            .or(record_timestamp)
            .map(str::to_owned),
        kind: record_type.clone().unwrap_or_else(|| "unknown".to_owned()),
        record_type,
        payload_type,
        actor,
        status: event_status,
        tool_name,
        summary: truncate(&summary),
        source: SourceLocation {
            file: relative_file.to_owned(),
            line,
            byte_offset: offset,
        },
        compatibility: event_compatibility,
        compatibility_reason: (event_compatibility != CompatibilityStatus::Supported)
            .then(|| "record or payload contains unsupported fields".to_owned()),
        data,
        extensions: Value::Object(extensions),
        raw,
    }
}

fn is_envelope_record_type(value: &str) -> bool {
    matches!(
        value,
        "session_meta"
            | "turn_context"
            | "event_msg"
            | "response_item"
            | "token_usage_record"
            | "world_state"
    )
}

fn legacy_record_type(value: &str) -> Option<&'static str> {
    match value {
        "message"
        | "reasoning"
        | "function_call"
        | "function_call_output"
        | "custom_tool_call"
        | "custom_tool_call_output"
        | "agent_message"
        | "ghost_snapshot"
        | "local_shell_call"
        | "web_search_call" => Some("response_item"),
        "task_started" | "task_complete" | "item_completed" | "token_count" | "error" | "retry"
        | "warning" | "stream_error" | "turn_aborted" | "context_compacted" => Some("event_msg"),
        _ => None,
    }
}

fn legacy_payload_type(value: &str) -> Option<&str> {
    legacy_record_type(value).map(|_| value)
}

fn classify(
    record_type: Option<&str>,
    payload: Option<&Map<String, Value>>,
    payload_type: Option<&str>,
) -> (
    String,
    EventStatus,
    Option<String>,
    String,
    bool,
    Option<String>,
) {
    let known_record = matches!(
        record_type,
        Some(
            "session_meta"
                | "turn_context"
                | "event_msg"
                | "response_item"
                | "token_usage_record"
                | "world_state"
        )
    );
    let actor = match payload_type {
        Some("message" | "reasoning" | "agent_message") => payload
            .and_then(|p| p.get("role"))
            .and_then(Value::as_str)
            .unwrap_or("assistant")
            .to_owned(),
        Some("function_call" | "custom_tool_call") => "assistant".to_owned(),
        Some("function_call_output" | "custom_tool_call_output") => "tool".to_owned(),
        _ => "system".to_owned(),
    };
    let status = match payload_type {
        Some("task_started") => EventStatus::Running,
        Some("task_complete") | Some("item_completed") => {
            if is_failure_status(payload.and_then(|p| p.get("status"))) {
                EventStatus::Error
            } else {
                EventStatus::Success
            }
        }
        Some("error") => EventStatus::Error,
        Some("retry") => EventStatus::Retry,
        Some("function_call_output" | "custom_tool_call_output")
            if payload_output_failed(payload) =>
        {
            EventStatus::Error
        }
        _ => EventStatus::Neutral,
    };
    let tool_name = payload
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let summary = match payload_type {
        Some("message") => payload
            .and_then(|p| content_text(p.get("content")))
            .or_else(|| payload.and_then(|p| p.get("message")).map(value_summary))
            .unwrap_or_else(|| "message".to_owned()),
        Some("function_call" | "custom_tool_call") => {
            let name = payload
                .and_then(|p| p.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("tool");
            match payload.and_then(|p| p.get("arguments")) {
                Some(arguments) => format!("{}: {}", name, compact_preview(arguments)),
                None => name.to_owned(),
            }
        }
        _ => payload
            .and_then(|p| {
                p.get("message")
                    .or_else(|| p.get("summary"))
                    .or_else(|| p.get("output"))
            })
            .map(value_summary)
            .unwrap_or_else(|| payload_type.or(record_type).unwrap_or("record").to_owned()),
    };
    let turn_id = payload
        .and_then(|p| p.get("turn_id"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    (actor, status, tool_name, summary, known_record, turn_id)
}

fn is_failure_status(value: Option<&Value>) -> bool {
    matches!(
        value.and_then(Value::as_str),
        Some("failed" | "error" | "cancelled" | "canceled")
    )
}

fn payload_output_failed(payload: Option<&Map<String, Value>>) -> bool {
    if is_failure_status(payload.and_then(|p| p.get("status"))) {
        return true;
    }
    payload
        .and_then(|p| p.get("exit_code"))
        .and_then(Value::as_i64)
        .is_some_and(|exit_code| exit_code != 0)
}

fn content_text(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) if !text.is_empty() => Some(truncate(text)),
        Some(Value::Array(_)) => message_text(value),
        Some(Value::Object(object)) => object
            .get("text")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(truncate),
        _ => None,
    }
}

fn compact_preview(value: &Value) -> String {
    let preview = value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string());
    truncate(&preview)
}

fn known_payload_fields(
    record_type: Option<&str>,
    payload_type: Option<&str>,
) -> HashSet<&'static str> {
    let mut fields = HashSet::new();
    for key in [
        "type",
        "session_id",
        "turn_id",
        "timestamp",
        "created_at",
        "status",
        "message",
        "summary",
        "output",
        "name",
        "call_id",
        "id",
        "role",
        "content",
        "arguments",
        "task_id",
        "item_id",
        "item_type",
        "input_tokens",
        "output_tokens",
        "total_tokens",
        "cached_input_tokens",
        "parent_session_id",
        "child_session_id",
        "agent_id",
        "retryable",
        "retry_of",
        "attempt",
        "reason",
        "sequence",
        "cwd",
        "agent_depth",
        "parent_turn_id",
    ] {
        fields.insert(key);
    }
    if record_type == Some("session_meta") {
        fields.extend(["started_at", "cli_version", "model_provider", "source"]);
    }
    if payload_type == Some("agent_message") {
        fields.insert("message");
    }
    fields
}

fn is_known_payload(record_type: Option<&str>, payload_type: Option<&str>) -> bool {
    match record_type {
        Some("session_meta" | "turn_context" | "token_usage_record" | "world_state") => true,
        Some("event_msg") => matches!(
            payload_type,
            Some(
                "task_started"
                    | "task_complete"
                    | "item_completed"
                    | "token_count"
                    | "error"
                    | "thread_settings_applied"
                    | "retry"
            )
        ),
        Some("response_item") => matches!(
            payload_type,
            Some(
                "message"
                    | "reasoning"
                    | "function_call"
                    | "function_call_output"
                    | "custom_tool_call"
                    | "custom_tool_call_output"
                    | "agent_message"
            )
        ),
        _ => false,
    }
}

fn token_values(payload: &Map<String, Value>) -> TokenTotals {
    TokenTotals {
        input: payload.get("input_tokens").and_then(Value::as_u64),
        output: payload.get("output_tokens").and_then(Value::as_u64),
        total: payload.get("total_tokens").and_then(Value::as_u64),
    }
}

fn add_tokens(payload: &Map<String, Value>, target: &mut TokenTotals) {
    target.add(token_values(payload));
}

fn add_token_count(payload: &Map<String, Value>, target: &mut TokenTotals) {
    let direct = token_values(payload);
    if direct.has_values() {
        target.add(direct);
        return;
    }
    let Some(info) = payload.get("info").and_then(Value::as_object) else {
        return;
    };
    if let Some(last) = info
        .get("last_token_usage")
        .and_then(Value::as_object)
        .map(token_values)
    {
        if last.has_values() {
            target.add(last);
            return;
        }
    }
    if let Some(total) = info
        .get("total_token_usage")
        .and_then(Value::as_object)
        .map(token_values)
    {
        target.replace_present(total);
    }
}
fn add_link(
    links: &mut Vec<SubagentLink>,
    child: &str,
    parent: &str,
    spawn_event_id: Option<String>,
) {
    if child.is_empty() || parent.is_empty() || child == parent {
        return;
    }
    if !links
        .iter()
        .any(|l| l.session_id == child && l.parent_session_id == parent)
    {
        links.push(SubagentLink {
            session_id: child.to_owned(),
            parent_session_id: parent.to_owned(),
            spawn_event_id,
            title: None,
            status: SessionStatus::Unknown,
        });
    }
}
fn combine_compatibility(a: CompatibilityStatus, b: CompatibilityStatus) -> CompatibilityStatus {
    use CompatibilityStatus::*;
    match (a, b) {
        (ParseError, _) | (_, ParseError) => ParseError,
        (Unknown, _) | (_, Unknown) => Unknown,
        (Partial, _) | (_, Partial) => Partial,
        (Unsupported, _) | (_, Unsupported) => Unsupported,
        _ => Supported,
    }
}
fn parse_error_event(
    file: &str,
    line: u64,
    offset: u64,
    ordinal: u64,
    reason: &str,
    bytes: &[u8],
    session_id: &str,
) -> CanonicalEvent {
    let snippet = truncate(&safe_text(bytes));
    CanonicalEvent {
        id: format!("parse-error:{}", line),
        session_id: session_id.to_owned(),
        turn_id: None,
        ordinal,
        timestamp: None,
        kind: "parse_error".to_owned(),
        record_type: None,
        payload_type: None,
        actor: "system".to_owned(),
        status: EventStatus::Error,
        tool_name: None,
        summary: reason.to_owned(),
        source: SourceLocation {
            file: file.to_owned(),
            line,
            byte_offset: offset,
        },
        compatibility: CompatibilityStatus::ParseError,
        compatibility_reason: Some(reason.to_owned()),
        data: serde_json::json!({"snippet": snippet}),
        extensions: Value::Object(Map::new()),
        raw: serde_json::json!({"snippet": snippet}),
    }
}
fn safe_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}
fn truncate(value: &str) -> String {
    value.chars().take(MAX_SNIPPET_CHARS).collect()
}
fn value_summary(value: &Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}
fn message_text(value: Option<&Value>) -> Option<String> {
    let items = value?.as_array()?;
    for item in items {
        if let Some(text) = item.get("text").and_then(Value::as_str) {
            if !text.is_empty() {
                return Some(truncate(text));
            }
        }
    }
    None
}
