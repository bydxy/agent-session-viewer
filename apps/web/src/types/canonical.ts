export type JsonPrimitive = string | number | boolean | null;
export type JsonValue = JsonPrimitive | JsonValue[] | { readonly [key: string]: JsonValue };

export interface SourceLocation {
  file: string;
  line: number;
  byte_offset: number;
}

export type CompatibilityStatus = 'supported' | 'partial' | 'unknown' | 'parse-error' | 'unsupported';
export type EventStatus = 'neutral' | 'running' | 'success' | 'retry' | 'error';

export interface CanonicalEvent {
  id: string;
  session_id: string;
  turn_id: string | null;
  ordinal: number;
  timestamp: string | null;
  kind: string;
  record_type: string | null;
  payload_type: string | null;
  actor: string;
  status: EventStatus;
  tool_name: string | null;
  summary: string;
  source: SourceLocation;
  compatibility: CompatibilityStatus;
  compatibility_reason: string | null;
  data: JsonValue;
  extensions: JsonValue;
  raw: JsonValue;
}

export type SessionStatus = 'active' | 'completed' | 'error' | 'unknown';

export interface SessionSummary {
  id: string;
  title: string;
  cwd_display: string;
  model: string | null;
  status: SessionStatus;
  started_at: string | null;
  updated_at: string | null;
  event_count: number;
  tool_calls: number;
  errors: number;
  token_total: number | null;
  token_input: number | null;
  token_output: number | null;
  source_file: string;
  compatibility: CompatibilityStatus;
}

export interface SubagentLink {
  session_id: string;
  parent_session_id: string;
  spawn_event_id: string | null;
  title: string | null;
  status: SessionStatus;
}

export interface SessionDetailPage {
  summary: SessionSummary;
  events: CanonicalEvent[];
  total_events: number;
  offset: number;
  has_more: boolean;
  subagents: SubagentLink[];
}

export interface SearchHit {
  session_id: string;
  event_id: string;
  ordinal: number;
  timestamp: string | null;
  actor: string;
  kind: string;
  snippet: string;
  source: SourceLocation;
  compatibility: CompatibilityStatus;
}

export interface AppDiagnostics {
  codex_home_display: string | null;
  index_db_ready: boolean;
  indexed_sessions: number;
  indexed_events: number;
  parse_errors: number;
  unknown_events: number;
  last_error: string | null;
  parser_version: string;
  source?: SourceDiagnostics;
}

export interface SourceDiagnostics {
  origin: string | null;
  root_found: boolean;
  sessions_found: boolean;
  archived_sessions_found: boolean;
  session_index_found: boolean;
  state_sqlite_found: boolean;
  rollout_files: number;
  archived_rollout_files: number;
  warnings: string[];
}

export type ExportFormat = 'json' | 'markdown';

export interface ExportPreview {
  session_id: string;
  format: ExportFormat;
  redacted_count: number;
  content: string;
  warnings: string[];
}

export interface ModelUsageStat {
  model: string;
  sessions: number;
  token_input: number | null;
  token_output: number | null;
  token_total: number | null;
}

export interface ToolUsageStat {
  tool_name: string;
  calls: number;
  errors: number;
}

export interface StatsOverview {
  total_sessions: number;
  total_events: number;
  total_errors: number;
  token_input: number | null;
  token_output: number | null;
  token_total: number | null;
  unknown_token_sessions: number;
  models: ModelUsageStat[];
  tools: ToolUsageStat[];
}

export interface ArchiveUpdateBatch {
  added_sessions: number;
  updated_session_ids: string[];
  new_events: number;
  parse_errors: number;
  indexing_in_progress: boolean;
}

export interface ListSessionsParams {
  query?: string;
  filter?: SessionStatus;
  limit?: number;
  cursor?: string;
}

export interface GetSessionDetailParams {
  session_id: string;
  offset?: number;
  limit?: number;
}

export interface SearchSessionsParams {
  query: string;
  limit?: number;
  cursor?: string;
}

export interface ExportSessionParams {
  session_id: string;
  format: ExportFormat;
  destination?: string;
  confirmed: boolean;
}

export interface AppStateDto {
  version: string;
  platform: string;
  codex_home_display: string | null;
  diagnostics: AppDiagnostics;
  indexing_in_progress: boolean;
}

export interface ListSessionsResult {
  sessions: SessionSummary[];
  total: number;
  next_cursor: string | null;
}

export interface SearchSessionsResult {
  hits: SearchHit[];
  total: number;
  next_cursor: string | null;
}
