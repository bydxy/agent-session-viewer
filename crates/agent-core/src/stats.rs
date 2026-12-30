//! Real statistics aggregation across sessions, models, tools, and tokens.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{
    CanonicalEvent, CompatibilityStatus, EventStatus, ModelUsageStat, SessionStatus,
    SessionSummary, StatsOverview, ToolUsageStat,
};

/// Timing and operation counts for one session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTimingStats {
    pub session_id: String,
    pub duration_ms: Option<u64>,
    pub first_timestamp: Option<String>,
    pub last_timestamp: Option<String>,
    pub tool_calls: u64,
    pub error_count: u64,
    pub retry_count: u64,
}

#[derive(Default)]
struct TokenAccumulator {
    value: u64,
    reported: bool,
}

impl TokenAccumulator {
    fn add(&mut self, value: Option<u64>) {
        if let Some(value) = value {
            self.reported = true;
            self.value = self.value.saturating_add(value);
        }
    }

    fn finish(&self) -> Option<u64> {
        self.reported.then_some(self.value)
    }
}

#[derive(Default)]
struct ModelAccumulator {
    sessions: u64,
    token_input: TokenAccumulator,
    token_output: TokenAccumulator,
    token_total: TokenAccumulator,
}

fn increment(value: &mut u64) {
    *value = value.saturating_add(1);
}

fn model_label(model: Option<&str>) -> String {
    match model {
        Some(model) if !model.trim().is_empty() => model.to_owned(),
        _ => "unknown".to_owned(),
    }
}

fn event_is_error(event: &CanonicalEvent) -> bool {
    event.status == EventStatus::Error || event.compatibility == CompatibilityStatus::ParseError
}

fn session_error_count(session: &SessionSummary) -> u64 {
    let status_error = if session.status == SessionStatus::Error {
        1
    } else {
        0
    };
    session.errors.max(status_error)
}

/// Aggregate archive statistics from the supplied session summaries and events.
///
/// Token fields are summed independently, so a missing input count does not
/// erase a reported output count. Missing `token_total` values are tracked in
/// `unknown_token_sessions` and never replaced with a derived estimate.
pub fn compute_stats_overview(
    sessions: &[SessionSummary],
    events: &[CanonicalEvent],
) -> StatsOverview {
    let mut token_input = TokenAccumulator::default();
    let mut token_output = TokenAccumulator::default();
    let mut token_total = TokenAccumulator::default();
    let mut unknown_token_sessions = 0;
    let mut models = BTreeMap::<String, ModelAccumulator>::new();

    for session in sessions {
        token_input.add(session.token_input);
        token_output.add(session.token_output);
        token_total.add(session.token_total);
        if session.token_total.is_none() {
            increment(&mut unknown_token_sessions);
        }

        let model = model_label(session.model.as_deref());
        let model_stats = models.entry(model).or_default();
        increment(&mut model_stats.sessions);
        model_stats.token_input.add(session.token_input);
        model_stats.token_output.add(session.token_output);
        model_stats.token_total.add(session.token_total);
    }

    let mut tools = BTreeMap::<String, ToolUsageStat>::new();
    let mut errors_by_session = BTreeMap::<String, u64>::new();
    for event in events {
        if event_is_error(event) {
            let count = errors_by_session
                .entry(event.session_id.clone())
                .or_default();
            increment(count);
        }
        if let Some(tool_name) = &event.tool_name {
            let tool = tools
                .entry(tool_name.clone())
                .or_insert_with(|| ToolUsageStat {
                    tool_name: tool_name.clone(),
                    calls: 0,
                    errors: 0,
                });
            increment(&mut tool.calls);
            if event_is_error(event) {
                increment(&mut tool.errors);
            }
        }
    }

    // Session summaries and event records can describe the same failure. Taking
    // the larger per-session count retains summary-only failures without adding
    // an event-derived failure twice.
    for session in sessions {
        let count = errors_by_session.entry(session.id.clone()).or_default();
        *count = (*count).max(session_error_count(session));
    }
    let total_errors = errors_by_session
        .values()
        .fold(0_u64, |total, count| total.saturating_add(*count));

    let mut model_stats = models
        .into_iter()
        .map(|(model, stats)| ModelUsageStat {
            model,
            sessions: stats.sessions,
            token_input: stats.token_input.finish(),
            token_output: stats.token_output.finish(),
            token_total: stats.token_total.finish(),
        })
        .collect::<Vec<_>>();
    model_stats.sort_by(|left, right| {
        right
            .sessions
            .cmp(&left.sessions)
            .then_with(|| left.model.cmp(&right.model))
    });

    let mut tool_stats = tools.into_values().collect::<Vec<_>>();
    tool_stats.sort_by(|left, right| {
        right
            .calls
            .cmp(&left.calls)
            .then_with(|| left.tool_name.cmp(&right.tool_name))
    });

    StatsOverview {
        total_sessions: sessions.len() as u64,
        total_events: events.len() as u64,
        total_errors,
        token_input: token_input.finish(),
        token_output: token_output.finish(),
        token_total: token_total.finish(),
        unknown_token_sessions,
        models: model_stats,
        tools: tool_stats,
    }
}

/// Compute timing and operation counts for one session.
///
/// Invalid timestamps are ignored. A valid timestamp that is earlier than the
/// preceding valid timestamp marks the session as regressed, making its
/// duration unavailable while retaining the original valid timestamp strings.
pub fn compute_session_timing(session_id: &str, events: &[CanonicalEvent]) -> SessionTimingStats {
    let mut first_timestamp = None;
    let mut last_timestamp = None;
    let mut first_millis = None;
    let mut last_millis = None;
    let mut previous_millis = None;
    let mut valid_timestamp_count = 0_u64;
    let mut clock_regressed = false;
    let mut tool_calls = 0_u64;
    let mut error_count = 0_u64;
    let mut retry_count = 0_u64;

    for event in events.iter().filter(|event| event.session_id == session_id) {
        if event.tool_name.is_some() {
            increment(&mut tool_calls);
        }
        if event_is_error(event) {
            increment(&mut error_count);
        }
        if event.status == EventStatus::Retry {
            increment(&mut retry_count);
        }

        let Some(timestamp) = event.timestamp.as_deref() else {
            continue;
        };
        let Some(millis) = parse_timestamp_millis(timestamp) else {
            continue;
        };

        if first_timestamp.is_none() {
            first_timestamp = Some(timestamp.to_owned());
            first_millis = Some(millis);
        }
        last_timestamp = Some(timestamp.to_owned());
        last_millis = Some(millis);
        if let Some(previous) = previous_millis {
            if millis < previous {
                clock_regressed = true;
            }
        }
        previous_millis = Some(millis);
        increment(&mut valid_timestamp_count);
    }

    let duration_ms = if valid_timestamp_count >= 2 && !clock_regressed {
        match (first_millis, last_millis) {
            (Some(first), Some(last)) => last
                .checked_sub(first)
                .and_then(|duration| u64::try_from(duration).ok()),
            _ => None,
        }
    } else {
        None
    };

    SessionTimingStats {
        session_id: session_id.to_owned(),
        duration_ms,
        first_timestamp,
        last_timestamp,
        tool_calls,
        error_count,
        retry_count,
    }
}

fn parse_timestamp_millis(timestamp: &str) -> Option<i64> {
    let bytes = timestamp.as_bytes();
    if bytes.len() < 20 {
        return None;
    }
    let year = parse_digits(bytes, 0, 4)? as i64;
    let month = parse_digits(bytes, 5, 2)? as i64;
    let day = parse_digits(bytes, 8, 2)? as i64;
    let hour = parse_digits(bytes, 11, 2)? as i64;
    let minute = parse_digits(bytes, 14, 2)? as i64;
    let second = parse_digits(bytes, 17, 2)? as i64;
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b'T' && bytes[10] != b't' && bytes[10] != b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
        || year == 0
        || month == 0
        || month > 12
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }

    let mut index = 19;
    let mut millis = 0_i64;
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        let fraction_start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        if index == fraction_start {
            return None;
        }
        let fraction_digits = (index - fraction_start).min(3);
        for offset in 0..fraction_digits {
            let digit = bytes[fraction_start + offset] - b'0';
            millis = millis * 10 + i64::from(digit);
        }
        for _ in fraction_digits..3 {
            millis *= 10;
        }
    }

    let (offset_sign, offset_hours, offset_minutes) = match bytes.get(index) {
        Some(b'Z') | Some(b'z') if index + 1 == bytes.len() => (1_i64, 0_i64, 0_i64),
        Some(b'+') | Some(b'-') => {
            let sign = if bytes[index] == b'+' { 1 } else { -1 };
            let offset_start = index + 1;
            let hours = parse_digits(bytes, offset_start, 2)? as i64;
            let (minutes_start, end) = if bytes.get(offset_start + 2) == Some(&b':') {
                (offset_start + 3, offset_start + 5)
            } else {
                (offset_start + 2, offset_start + 4)
            };
            if end != bytes.len() {
                return None;
            }
            let minutes = parse_digits(bytes, minutes_start, 2)? as i64;
            if hours > 23 || minutes > 59 {
                return None;
            }
            (sign, hours, minutes)
        }
        _ => return None,
    };

    let days = days_from_civil(year, month, day);
    let local_millis = days
        .checked_mul(86_400_000)?
        .checked_add(hour.checked_mul(3_600_000)?)?
        .checked_add(minute.checked_mul(60_000)?)?
        .checked_add(second.checked_mul(1_000)?)?
        .checked_add(millis)?;
    let offset_millis = offset_hours
        .checked_mul(3_600_000)?
        .checked_add(offset_minutes.checked_mul(60_000)?)?
        .checked_mul(offset_sign)?;
    local_millis.checked_sub(offset_millis)
}

fn parse_digits(bytes: &[u8], start: usize, length: usize) -> Option<u32> {
    let end = start.checked_add(length)?;
    let digits = bytes.get(start..end)?;
    let mut value = 0_u32;
    for digit in digits {
        if !digit.is_ascii_digit() {
            return None;
        }
        value = value
            .checked_mul(10)?
            .checked_add(u32::from(*digit - b'0'))?;
    }
    Some(value)
}

fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let adjusted_year = year - i64::from(month <= 2);
    let era = if adjusted_year >= 0 {
        adjusted_year / 400
    } else {
        (adjusted_year - 399) / 400
    };
    let year_of_era = adjusted_year - era * 400;
    let month_prime = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}
