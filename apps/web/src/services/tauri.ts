import type {
  AppStateDto,
  AppDiagnostics,
  ArchiveUpdateBatch,
  CanonicalEvent,
  ExportPreview,
  ExportSessionParams,
  GetSessionDetailParams,
  JsonValue,
  ListSessionsParams,
  ListSessionsResult,
  SearchSessionsParams,
  SearchSessionsResult,
  SessionDetailPage,
  StatsOverview,
} from '../types';
import type { ArchiveUpdateHandler, SessionViewerClient, TauriRuntimeInternals, Unsubscribe } from './client';
import { SessionViewerError } from './errors';
import { assertCanonicalEvent, isArchiveUpdateBatch, isRecord } from './validators';

const invokeWithSignal = async <T>(runtime: TauriRuntimeInternals, command: string, args: unknown, signal?: AbortSignal): Promise<T> => {
  if (signal?.aborted) throw new SessionViewerError('aborted', 'The request was aborted.');
  try {
    const value = await runtime.invoke<T>(command, args);
    if (signal?.aborted) throw new SessionViewerError('aborted', 'The request was aborted.');
    return value;
  } catch (error) {
    if (error instanceof SessionViewerError) throw error;
    throw new SessionViewerError('unknown', `Tauri command failed: ${command}`, { cause: error });
  }
};

const validateDetail = (value: SessionDetailPage): SessionDetailPage => {
  if (!isRecord(value) || !Array.isArray(value.events)) throw new SessionViewerError('invalid_payload', 'Tauri returned an invalid session detail payload.');
  for (const event of value.events) assertCanonicalEvent(event);
  return value;
};

export const createTauriSessionViewerClient = (runtime: TauriRuntimeInternals): SessionViewerClient => ({
  getAppState: (signal) => invokeWithSignal<AppStateDto>(runtime, 'get_app_state', undefined, signal),
  getSourceDiagnostics: async (signal) => (await invokeWithSignal<AppStateDto>(runtime, 'get_app_state', undefined, signal)).diagnostics as AppDiagnostics,
  listSessions: (params: ListSessionsParams = {}, signal) => invokeWithSignal<ListSessionsResult>(runtime, 'list_sessions', params, signal),
  getSessionDetail: async (params: GetSessionDetailParams, signal) => validateDetail(await invokeWithSignal<SessionDetailPage>(runtime, 'get_session_detail', params, signal)),
  getEventRaw: (sessionId: string, eventId: string, signal) => invokeWithSignal<JsonValue>(runtime, 'get_event_raw', { session_id: sessionId, event_id: eventId }, signal),
  searchSessions: (params: SearchSessionsParams, signal) => invokeWithSignal<SearchSessionsResult>(runtime, 'search_sessions', params, signal),
  selectCodexHome: (signal) => invokeWithSignal<string | null>(runtime, 'select_codex_home', undefined, signal),
  rebuildIndex: async (signal) => { await invokeWithSignal<void>(runtime, 'rebuild_index', undefined, signal); },
  previewExport: (params: ExportSessionParams, signal) => invokeWithSignal<ExportPreview>(runtime, 'preview_export', params, signal),
  exportSession: async (params: ExportSessionParams, signal) => { await invokeWithSignal<void>(runtime, 'export_session', params, signal); },
  getStatsOverview: (signal) => invokeWithSignal<StatsOverview>(runtime, 'get_stats_overview', undefined, signal),
  openSafeUrl: async (url: string, signal) => {
    let parsed: URL;
    try { parsed = new URL(url); } catch (error) { throw new SessionViewerError('invalid_request', 'Only valid HTTP(S) URLs can be opened.', { cause: error }); }
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') throw new SessionViewerError('invalid_request', 'Only HTTP(S) URLs can be opened.');
    await invokeWithSignal<void>(runtime, 'open_safe_url', { url: parsed.toString() }, signal);
  },
  openCodexHome: async (signal) => { await invokeWithSignal<void>(runtime, 'open_codex_home', undefined, signal); },
  subscribeArchiveUpdates: async (handler: ArchiveUpdateHandler): Promise<Unsubscribe> => {
    const wrapped = (event: { payload: ArchiveUpdateBatch }): void => {
      if (isArchiveUpdateBatch(event.payload)) handler(event.payload);
    };
    if (runtime.listen) {
      return runtime.listen<ArchiveUpdateBatch>('archive://updated', wrapped);
    }
    if (runtime.transformCallback) {
      const callbackId = runtime.transformCallback<{ payload: ArchiveUpdateBatch }>(wrapped, false);
      const eventId = await runtime.invoke<number>('plugin:event|listen', {
        event: 'archive://updated',
        target: { kind: 'Any' },
        handler: callbackId,
      });
      return () => {
        void runtime.invoke<void>('plugin:event|unlisten', { event: 'archive://updated', eventId }).catch(() => undefined);
      };
    }
    throw new SessionViewerError('transport_unavailable', 'Tauri event listener is unavailable in this runtime.');
  },
});

export type { CanonicalEvent };
