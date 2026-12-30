import type {
  ArchiveUpdateBatch,
  CanonicalEvent,
  JsonValue,
  SearchHit,
  SourceLocation,
} from '../types';

const COMPATIBILITY = new Set(['supported', 'partial', 'unknown', 'parse-error', 'unsupported']);
const EVENT_STATUS = new Set(['neutral', 'running', 'success', 'retry', 'error']);
const SESSION_STATUS = new Set(['active', 'completed', 'error', 'unknown']);
export const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);
const isString = (value: unknown): value is string => typeof value === 'string';
const isNumber = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value) && Number.isInteger(value) && value >= 0;
const isNullableString = (value: unknown): value is string | null => value === null || isString(value);
const isJsonValue = (value: unknown): value is JsonValue => {
  if (value === null || typeof value === 'string' || typeof value === 'boolean') return true;
  if (typeof value === 'number') return Number.isFinite(value);
  if (Array.isArray(value)) return value.every(isJsonValue);
  return isRecord(value) && Object.values(value).every(isJsonValue);
};
const isSourceLocation = (value: unknown): value is SourceLocation => {
  if (!isRecord(value)) return false;
  return isString(value.file) && isNumber(value.line) && isNumber(value.byte_offset);
};

export class PayloadValidationError extends Error {
  readonly code = 'invalid_payload';
  readonly payload: unknown;

  constructor(message: string, payload: unknown) {
    super(message);
    this.name = 'PayloadValidationError';
    this.payload = payload;
  }
}

export const isCanonicalEvent = (value: unknown): value is CanonicalEvent => {
  if (!isRecord(value)) return false;
  return isString(value.id)
    && isString(value.session_id)
    && isNullableString(value.turn_id)
    && isNumber(value.ordinal)
    && isNullableString(value.timestamp)
    && isString(value.kind)
    && isNullableString(value.record_type)
    && isNullableString(value.payload_type)
    && isString(value.actor)
    && isString(value.status)
    && EVENT_STATUS.has(value.status)
    && isNullableString(value.tool_name)
    && isString(value.summary)
    && isSourceLocation(value.source)
    && isString(value.compatibility)
    && COMPATIBILITY.has(value.compatibility)
    && isNullableString(value.compatibility_reason)
    && isJsonValue(value.data)
    && isJsonValue(value.extensions)
    && isJsonValue(value.raw);
};

export const assertCanonicalEvent = (value: unknown): CanonicalEvent => {
  if (!isCanonicalEvent(value)) throw new PayloadValidationError('Invalid CanonicalEvent payload', value);
  return value;
};

export const isArchiveUpdateBatch = (value: unknown): value is ArchiveUpdateBatch => {
  if (!isRecord(value)) return false;
  return isNumber(value.added_sessions)
    && Array.isArray(value.updated_session_ids)
    && value.updated_session_ids.every(isString)
    && isNumber(value.new_events)
    && isNumber(value.parse_errors)
    && typeof value.indexing_in_progress === 'boolean';
};

export const assertArchiveUpdateBatch = (value: unknown): ArchiveUpdateBatch => {
  if (!isArchiveUpdateBatch(value)) throw new PayloadValidationError('Invalid ArchiveUpdateBatch payload', value);
  return value;
};

export const isSessionStatus = (value: unknown): boolean => isString(value) && SESSION_STATUS.has(value);

export const isJsonObject = (value: unknown): value is Record<string, JsonValue> => isRecord(value) && Object.values(value).every(isJsonValue);

export const isSearchHit = (value: unknown): value is SearchHit => {
  if (!isRecord(value)) return false;
  return isString(value.session_id) && isString(value.event_id) && isNumber(value.ordinal)
    && isNullableString(value.timestamp) && isString(value.actor) && isString(value.kind)
    && isString(value.snippet) && isSourceLocation(value.source) && isString(value.compatibility)
    && COMPATIBILITY.has(value.compatibility);
};

