import { createHttpSessionViewerClient } from './http';
import { createInMemorySessionViewerClient } from './memory';
import { SessionViewerError } from './errors';
import { createTauriSessionViewerClient } from './tauri';
import type { InMemorySessionViewerSeed } from './memory';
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
  StatsOverview,
} from '../types';

export type ArchiveUpdateHandler = (batch: ArchiveUpdateBatch) => void;
export type Unsubscribe = () => void;

export interface SessionViewerClient {
  getAppState(signal?: AbortSignal): Promise<AppStateDto>;
  getSourceDiagnostics(signal?: AbortSignal): Promise<AppDiagnostics>;
  listSessions(params?: ListSessionsParams, signal?: AbortSignal): Promise<ListSessionsResult>;
  getSessionDetail(params: GetSessionDetailParams, signal?: AbortSignal): Promise<SessionDetailPage>;
  getEventRaw(sessionId: string, eventId: string, signal?: AbortSignal): Promise<JsonValue>;
  searchSessions(params: SearchSessionsParams, signal?: AbortSignal): Promise<SearchSessionsResult>;
  selectCodexHome(signal?: AbortSignal): Promise<string | null>;
  rebuildIndex(signal?: AbortSignal): Promise<void>;
  previewExport(params: ExportSessionParams, signal?: AbortSignal): Promise<ExportPreview>;
  exportSession(params: ExportSessionParams, signal?: AbortSignal): Promise<void>;
  getStatsOverview(signal?: AbortSignal): Promise<StatsOverview>;
  openSafeUrl(url: string, signal?: AbortSignal): Promise<void>;
  openCodexHome(signal?: AbortSignal): Promise<void>;
  subscribeArchiveUpdates(handler: ArchiveUpdateHandler): Promise<Unsubscribe>;
}

export interface TauriInvoke {
  <T>(command: string, args?: unknown): Promise<T>;
}
export type TauriUnlisten = () => void;
export type TauriListen = <T>(event: string, handler: (event: { payload: T }) => void) => Promise<TauriUnlisten>;

export interface TauriRuntimeInternals {
  invoke: TauriInvoke;
  listen?: TauriListen;
  transformCallback?: <T>(callback: (event: T) => void, once?: boolean) => number;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriRuntimeInternals;
    __ASV_LOCAL_WEB__?: boolean;
  }
}

export interface SessionViewerClientOptions {
  mode?: 'auto' | 'tauri' | 'http' | 'memory';
  baseUrl?: string;
  fetchImpl?: typeof fetch;
  eventSourceFactory?: (url: string) => EventSource;
  memorySeed?: InMemorySessionViewerSeed;
}

export const createSessionViewerClient = (options: SessionViewerClientOptions = {}): SessionViewerClient => {
  const mode = options.mode ?? 'auto';
  if (mode === 'memory') return createInMemorySessionViewerClient(options.memorySeed);
  const runtime = typeof window !== 'undefined' ? window.__TAURI_INTERNALS__ : undefined;
  if ((mode === 'auto' || mode === 'tauri') && runtime) return createTauriSessionViewerClient(runtime);
  if (mode === 'http' || (mode === 'auto' && typeof window !== 'undefined' && window.__ASV_LOCAL_WEB__ === true)) {
    const httpOptions: Pick<SessionViewerClientOptions, 'baseUrl' | 'fetchImpl' | 'eventSourceFactory'> = {};
    if (options.baseUrl !== undefined) httpOptions.baseUrl = options.baseUrl;
    if (options.fetchImpl !== undefined) httpOptions.fetchImpl = options.fetchImpl;
    if (options.eventSourceFactory !== undefined) httpOptions.eventSourceFactory = options.eventSourceFactory;
    return createHttpSessionViewerClient(httpOptions);
  }
  throw new SessionViewerError('transport_unavailable', 'No session viewer backend is available. Start the Tauri host or explicitly enable local Web mode.');
};

export { RequestSequencer } from './errors';
