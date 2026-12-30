const SUPPORTED_RECORD_TYPES = new Set([
  'session_meta',
  'event_msg',
  'response_item',
  'token_usage_record',
  'turn_context',
  'world_state',
  'inter_agent_communication_metadata',
]);

const KNOWN_PAYLOAD_TYPES = new Map([
  ['event_msg', new Set([
    'task_started',
    'task_complete',
    'item_completed',
    'token_count',
    'thread_settings_applied',
  ])],
  ['response_item', new Set([
    'reasoning',
    'message',
    'custom_tool_call',
    'custom_tool_call_output',
    'function_call',
    'function_call_output',
    'agent_message',
    'additional_tools',
  ])],
]);

function nullableString(value) {
  return typeof value === 'string' && value.length > 0 ? value : null;
}

function nullableInteger(value) {
  return Number.isInteger(value) ? value : null;
}

function getPayload(record) {
  return record && record.payload && typeof record.payload === 'object'
    ? record.payload
    : null;
}

function getPayloadType(record) {
  const payload = getPayload(record);
  return nullableString(payload?.type);
}

function getSessionId(record) {
  const payload = getPayload(record);
  const fallbackId = record?.type === 'session_meta' ? payload?.id : null;
  return nullableString(payload?.session_id ?? payload?.thread_id ?? fallbackId);
}

function getTurnId(record) {
  const payload = getPayload(record);
  return nullableString(
    payload?.turn_id
      ?? payload?.root_turn_id
      ?? payload?.turn_attribution?.turn_id,
  );
}

function sourceLocation(source = {}) {
  return {
    file: nullableString(source.sourceFile ?? source.file),
    line: nullableInteger(source.lineNumber ?? source.line),
    byteOffset: nullableInteger(source.byteOffset),
  };
}

function compatibilityForRecord(recordType, payloadType) {
  if (!SUPPORTED_RECORD_TYPES.has(recordType)) {
    return {
      status: 'unknown',
      reason: 'unknown-record-type',
    };
  }

  const knownPayloads = KNOWN_PAYLOAD_TYPES.get(recordType);
  if (payloadType && knownPayloads && !knownPayloads.has(payloadType)) {
    return {
      status: 'partial',
      reason: 'unknown-payload-type',
    };
  }

  return { status: 'supported', reason: null };
}

/**
 * Convert one Codex rollout record into a stable, UI-facing event shape.
 * The original record is retained so unknown fields can be inspected later.
 */
export function normalizeRecord(record, source = {}) {
  if (!record || typeof record !== 'object' || Array.isArray(record)) {
    return createParseErrorEvent('Record is not a JSON object', String(record), source);
  }

  const recordType = nullableString(record.type);
  const payloadType = getPayloadType(record);
  const knownRecord = recordType !== null && SUPPORTED_RECORD_TYPES.has(recordType);
  const compatibility = compatibilityForRecord(recordType, payloadType);

  return {
    kind: knownRecord ? recordType : 'unknown_record',
    recordType,
    payloadType,
    timestamp: nullableString(record.timestamp),
    ordinal: nullableInteger(record.ordinal),
    sessionId: getSessionId(record),
    turnId: getTurnId(record),
    source: sourceLocation(source),
    data: getPayload(record),
    raw: record,
    compatibility,
  };
}

export function normalizeIndexEntry(entry, source = {}) {
  const sessionId = nullableString(entry?.id ?? entry?.session_id);
  return {
    kind: 'session_index_entry',
    recordType: 'session_index_entry',
    payloadType: null,
    timestamp: nullableString(entry?.updated_at),
    ordinal: null,
    sessionId,
    turnId: null,
    source: sourceLocation(source),
    data: entry && typeof entry === 'object' ? entry : null,
    raw: entry,
    compatibility: { status: 'supported', reason: null },
  };
}

export function createParseErrorEvent(message, rawLine, source = {}) {
  return {
    kind: 'parse_error',
    recordType: null,
    payloadType: null,
    timestamp: null,
    ordinal: null,
    sessionId: null,
    turnId: null,
    source: sourceLocation(source),
    data: { message, rawLine },
    raw: rawLine,
    compatibility: { status: 'parse-error', reason: message },
  };
}

export function createUnsupportedSourceEvent(source, reason = 'unsupported-compression') {
  return {
    kind: 'unsupported_source',
    recordType: null,
    payloadType: null,
    timestamp: null,
    ordinal: null,
    sessionId: null,
    turnId: null,
    source: sourceLocation(source),
    data: {
      format: source.format ?? null,
      reason,
    },
    raw: null,
    compatibility: { status: 'unsupported', reason },
  };
}

export { KNOWN_PAYLOAD_TYPES, SUPPORTED_RECORD_TYPES };
