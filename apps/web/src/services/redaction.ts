import type { JsonValue } from '../types';

const REDACTED = '[REDACTED]';
const REDACTED_ACCOUNT = '[REDACTED_ACCOUNT]';
const REDACTED_GIT_REMOTE = '[REDACTED_GIT_REMOTE]';
const REDACTED_EMAIL = '[REDACTED_EMAIL]';

const GIT_REMOTE_RE = /https:\/\/[^\s/@:]+(?::[^\s/@]*)?@[^\s]+/gi;
const WINDOWS_USER_PATH_RE = /[a-z]:[\\/]+users[\\/]+[^\s"'<>|]+/gi;
const WINDOWS_DRIVE_PATH_RE = /[a-z]:[\\/]+[^\s"'<>|]+/gi;
const UNC_PATH_RE = /\\\\[^\s"'<>|]+(?:[\\/][^\s"'<>|]+)+/gi;
const POSIX_HOME_PATH_RE = /\/(?:users|home)\/[^\s"'<>|]+(?:\/[^\s"'<>|]+)*/gi;
const BEARER_RE = /\bbearer\s+[A-Za-z0-9._~+/=-]{8,}/gi;
const PROVIDER_TOKEN_RE = /\b(?:sk-|ghp_|gho_|github_pat_)[A-Za-z0-9_-]{12,}/gi;
const AWS_KEY_RE = /\bAKIA[0-9A-Z]{16}\b/gi;
const UUID_RE = /\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b/gi;
const HEX_SECRET_RE = /\b[0-9a-f]{32,}\b/gi;
const EMAIL_RE = /\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b/gi;
const ACCOUNT_ID_RE = /\b(?:acct|account|user)[_-](?:id[_-]?)?[A-Za-z0-9][A-Za-z0-9._-]{2,}\b/gi;
const SECRET_KV_RE = /(\b(?:api[_-]?key|access[_-]?token|refresh[_-]?token|session[_-]?token|client[_-]?secret|password|passwd|secret|cookie|authorization|token)\s*[:=]\s*)([^\s"'&,;]+)/gi;
const SECRET_KEY_NAME_RE = /(token|secret|password|passwd|api[_-]?key|authorization|cookie)/i;
const ACCOUNT_KEY_NAME_RE = /^(?:user[_-]?id|account[_-]?id|account|username|login)$/i;
const EMAIL_KEY_NAME_RE = /^(?:email|mail)$/i;
const ENVELOPE_ID_KEYS = new Set(['id', 'session_id', 'turn_id', 'parent_session_id', 'spawn_event_id']);
const UNTRUSTED_PATH_SEGMENTS = new Set([
  'data',
  'raw',
  'extensions',
  'output',
  'model_output',
  'response_item',
  'function_call',
  'custom_tool_call',
  'arguments',
  'input',
  'payload',
]);
const CLEAN_UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

const isJsonObject = (value: JsonValue): value is { readonly [key: string]: JsonValue } =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const isSafeEnvelopePath = (path: readonly string[]): boolean => {
  if (path.some((segment) => UNTRUSTED_PATH_SEGMENTS.has(segment.toLowerCase()))) {
    return false;
  }
  if (path.length === 1 && path[0] !== undefined && ENVELOPE_ID_KEYS.has(path[0])) {
    return true;
  }
  return path.length === 2 && path[0] === 'session_meta' && path[1] === 'id';
};

const sanitizeTextCore = (input: string, redactUuid: boolean): string => {
  const step = input
    .replace(GIT_REMOTE_RE, REDACTED_GIT_REMOTE)
    .replace(WINDOWS_USER_PATH_RE, '<USER_HOME>')
    .replace(WINDOWS_DRIVE_PATH_RE, '<PATH>')
    .replace(UNC_PATH_RE, '<PATH>')
    .replace(POSIX_HOME_PATH_RE, '<USER_HOME>')
    .replace(BEARER_RE, 'Bearer [REDACTED]')
    .replace(PROVIDER_TOKEN_RE, REDACTED)
    .replace(AWS_KEY_RE, REDACTED)
    .replace(EMAIL_RE, REDACTED_EMAIL)
    .replace(ACCOUNT_ID_RE, REDACTED_ACCOUNT)
    .replace(SECRET_KV_RE, `$1${REDACTED}`);
  return (redactUuid ? step.replace(UUID_RE, REDACTED) : step).replace(HEX_SECRET_RE, REDACTED);
};

/** Defense-in-depth display/clipboard sanitization aligned with core redaction rules. */
export const sanitizeClipboardText = (input: string): string => sanitizeTextCore(input, true);

/** Recursively sanitize a canonical or raw JSON value using Core protocol-position UUID rules. */
export const sanitizeJsonValue = (
  value: JsonValue,
  path: readonly string[] = [],
  key?: string,
): JsonValue => {
  if (key && SECRET_KEY_NAME_RE.test(key)) return REDACTED;
  if (key && ACCOUNT_KEY_NAME_RE.test(key)) return REDACTED_ACCOUNT;
  if (key && EMAIL_KEY_NAME_RE.test(key)) return REDACTED_EMAIL;
  if (typeof value === 'string') {
    const allowUuid = isSafeEnvelopePath(path);
    if (allowUuid && CLEAN_UUID_RE.test(value)) {
      return value;
    }
    return sanitizeTextCore(value, !allowUuid);
  }
  if (Array.isArray(value)) {
    return value.map((item, index) => sanitizeJsonValue(item, [...path, String(index)]));
  }
  if (isJsonObject(value)) {
    return Object.fromEntries(
      Object.entries(value).map(([childKey, childValue]) => [
        childKey,
        sanitizeJsonValue(childValue, [...path, childKey], childKey),
      ]),
    );
  }
  return value;
};
