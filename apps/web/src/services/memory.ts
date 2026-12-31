import type {
  AppStateDto,
  AppDiagnostics,
  ArchiveUpdateBatch,
  ExportPreview,
  ExportSessionParams,
  GetSessionDetailParams,
  JsonValue,
  ListSessionsParams,
  ListSessionsResult,
  SearchSessionsParams,
  SearchSessionsResult,
  SessionDetailPage,
  SessionSummary,
  StatsOverview,
} from '../types';
import type { ArchiveUpdateHandler, SessionViewerClient, Unsubscribe } from './client';

export interface InMemorySessionViewerSeed {
  appState?: AppStateDto;
  sessions?: SessionSummary[];
  details?: SessionDetailPage[];
  stats?: StatsOverview;
}

export interface InMemorySessionViewerClient extends SessionViewerClient {
  emitArchiveUpdate(batch: ArchiveUpdateBatch): void;
  setAppState(state: AppStateDto): void;
}

export const createInMemorySessionViewerClient = (seed: InMemorySessionViewerSeed = {}): InMemorySessionViewerClient => {
  let appState: AppStateDto = seed.appState ?? {
    version: 'test', platform: 'memory', codex_home_display: null,
    diagnostics: { codex_home_display: null, index_db_ready: true, indexed_sessions: seed.sessions?.length ?? 0, indexed_events: 0, parse_errors: 0, unknown_events: 0, last_error: null, parser_version: 'test' },
    indexing_in_progress: false,
  };
  const sessions = [...(seed.sessions ?? [])];
  const details = new Map((seed.details ?? []).map((detail) => [detail.summary.id, detail]));
  const handlers = new Set<ArchiveUpdateHandler>();
  const emptyStats: StatsOverview = { total_sessions: sessions.length, total_events: 0, total_errors: 0, token_input: null, token_output: null, token_total: null, unknown_token_sessions: 0, models: [], tools: [] };
  const stats = seed.stats ?? emptyStats;

  return {
    getAppState: async () => appState,
    getSourceDiagnostics: async (): Promise<AppDiagnostics> => appState.diagnostics,
    listSessions: async (params: ListSessionsParams = {}): Promise<ListSessionsResult> => {
      const query = params.query?.toLowerCase() ?? '';
      const filtered = sessions.filter((session) => (!params.filter || session.status === params.filter) && (!query || session.title.toLowerCase().includes(query) || session.id.toLowerCase().includes(query)));
      const limit = Math.min(200, Math.max(1, params.limit ?? 50));
      const start = params.cursor ? Number.parseInt(params.cursor, 10) : 0;
      const page = Number.isFinite(start) && start >= 0 ? filtered.slice(start, start + limit) : filtered.slice(0, limit);
      const next = (start + page.length) < filtered.length ? String(start + page.length) : null;
      return { sessions: page, total: filtered.length, next_cursor: next };
    },
    getSessionDetail: async (params: GetSessionDetailParams): Promise<SessionDetailPage> => {
      const detail = details.get(params.session_id);
      if (!detail) throw new Error(`Unknown session: ${params.session_id}`);
      const offset = params.offset ?? 0;
      const limit = params.limit ?? detail.events.length;
      const events = detail.events.slice(offset, offset + limit);
      return { ...detail, events, offset, has_more: offset + events.length < detail.events.length };
    },
    getEventRaw: async (sessionId: string, eventId: string): Promise<JsonValue> => {
      const event = details.get(sessionId)?.events.find((candidate) => candidate.id === eventId);
      if (!event) throw new Error(`Unknown event: ${eventId}`);
      return event.raw;
    },
    searchSessions: async (params: SearchSessionsParams): Promise<SearchSessionsResult> => {
      const query = params.query.toLowerCase();
      const hits = [...details.values()].flatMap((detail) => detail.events.filter((event) => event.summary.toLowerCase().includes(query)).map((event) => ({ session_id: event.session_id, event_id: event.id, ordinal: event.ordinal, timestamp: event.timestamp, actor: event.actor, kind: event.kind, snippet: event.summary, source: event.source, compatibility: event.compatibility })));
      const limit = Math.max(1, params.limit ?? 50);
      return { hits: hits.slice(0, limit), total: hits.length, next_cursor: null };
    },
    selectCodexHome: async () => appState.codex_home_display,
    rebuildIndex: async () => undefined,
    previewExport: async (params: ExportSessionParams): Promise<ExportPreview> => ({ session_id: params.session_id, format: params.format, redacted_count: 0, content: '', warnings: [] }),
    exportSession: async () => undefined,
    getStatsOverview: async () => stats,
    openSafeUrl: async () => undefined,
    openCodexHome: async () => undefined,
    subscribeArchiveUpdates: async (handler): Promise<Unsubscribe> => { handlers.add(handler); return () => handlers.delete(handler); },
    emitArchiveUpdate: (batch) => handlers.forEach((handler) => handler(batch)),
    setAppState: (state) => { appState = state; },
  };
};

export const createMockSessionViewerClient = createInMemorySessionViewerClient;
