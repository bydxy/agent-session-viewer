import type {
  AppStateDto,
  AppDiagnostics,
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
import type { ArchiveUpdateHandler, SessionViewerClient, SessionViewerClientOptions, Unsubscribe } from './client';
import { SessionViewerError } from './errors';
import { assertCanonicalEvent, isArchiveUpdateBatch, isRecord } from './validators';

type FetchLike = typeof fetch;
type EventSourceLike = Pick<EventSource, 'addEventListener' | 'removeEventListener' | 'close'>;

const joinUrl = (baseUrl: string, path: string): string => `${baseUrl.replace(/\/$/, '')}${path}`;

const readErrorMessage = async (response: Response): Promise<string> => {
  try {
    const body: unknown = await response.json();
    if (typeof body === 'object' && body !== null && 'message' in body && typeof body.message === 'string') return body.message;
  } catch {
    // The status text remains the structured fallback.
  }
  return response.statusText || `HTTP ${response.status}`;
};

const requestJson = async <T>(fetchImpl: FetchLike, url: string, init: RequestInit, signal?: AbortSignal): Promise<T> => {
  if (signal?.aborted) throw new SessionViewerError('aborted', 'The request was aborted.', { endpoint: url });
  try {
    const requestInit: RequestInit = { ...init };
    if (signal) requestInit.signal = signal;
    const response = await fetchImpl(url, requestInit);
    if (!response.ok) {
      throw new SessionViewerError('http_error', await readErrorMessage(response), { status: response.status, endpoint: url });
    }
    return await response.json() as T;
  } catch (error) {
    if (error instanceof SessionViewerError) throw error;
    if (signal?.aborted) throw new SessionViewerError('aborted', 'The request was aborted.', { cause: error, endpoint: url });
    throw new SessionViewerError('transport_unavailable', 'The local Web backend could not be reached.', { cause: error, endpoint: url });
  }
};

const post = (body: unknown): RequestInit => ({ method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });

const validateDetail = (value: unknown): SessionDetailPage => {
  if (!isRecord(value) || !Array.isArray(value.events)) throw new SessionViewerError('invalid_payload', 'HTTP returned an invalid session detail payload.');
  try {
    for (const event of value.events) assertCanonicalEvent(event);
  } catch (error) {
    throw new SessionViewerError('invalid_payload', 'HTTP returned an invalid CanonicalEvent payload.', { cause: error });
  }
  return value as unknown as SessionDetailPage;
};

export const createHttpSessionViewerClient = (options: Pick<SessionViewerClientOptions, 'baseUrl' | 'fetchImpl' | 'eventSourceFactory'> = {}): SessionViewerClient => {
  const fetchImpl = options.fetchImpl ?? (typeof fetch === 'function' ? fetch.bind(globalThis) : undefined);
  if (!fetchImpl) throw new SessionViewerError('transport_unavailable', 'Fetch is unavailable in this runtime.');
  const baseUrl = options.baseUrl ?? (typeof window !== 'undefined' ? window.location.origin : '');
  if (!baseUrl) throw new SessionViewerError('transport_unavailable', 'A local Web base URL is required.');
  const request = <T>(path: string, init: RequestInit = {}, signal?: AbortSignal): Promise<T> => requestJson(fetchImpl, joinUrl(baseUrl, path), init, signal);

  return {
    getAppState: (signal) => request<AppStateDto>('/api/state', {}, signal),
    getSourceDiagnostics: (signal) => request<AppDiagnostics>('/api/diagnostics', {}, signal),
    listSessions: (params: ListSessionsParams = {}, signal) => request<ListSessionsResult>(`/api/sessions${toQuery(params)}`, {}, signal),
    getSessionDetail: async (params: GetSessionDetailParams, signal) => validateDetail(await request<unknown>(`/api/sessions/${encodeURIComponent(params.session_id)}${toQuery({ offset: params.offset, limit: params.limit })}`, {}, signal)),
    getEventRaw: (sessionId: string, eventId: string, signal) => request<JsonValue>(`/api/sessions/${encodeURIComponent(sessionId)}/events/${encodeURIComponent(eventId)}/raw`, {}, signal),
    searchSessions: (params: SearchSessionsParams, signal) => request<SearchSessionsResult>(`/api/search${toQuery(params)}`, {}, signal),
    selectCodexHome: (signal) => request<string | null>('/api/codex-home/select', post({}), signal),
    rebuildIndex: async (signal) => { await request<unknown>('/api/index/rebuild', post({}), signal); },
    previewExport: (params: ExportSessionParams, signal) => request<ExportPreview>('/api/export/preview', post(params), signal),
    exportSession: async (params: ExportSessionParams, signal) => { await request<unknown>('/api/export', post(params), signal); },
    getStatsOverview: (signal) => request<StatsOverview>('/api/stats', {}, signal),
    openSafeUrl: async (url: string, signal) => {
      let parsed: URL;
      try { parsed = new URL(url); } catch (error) { throw new SessionViewerError('invalid_request', 'Only valid HTTP(S) URLs can be opened.', { cause: error }); }
      if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') throw new SessionViewerError('invalid_request', 'Only HTTP(S) URLs can be opened.');
      await request<unknown>('/api/open-url', post({ url: parsed.toString() }), signal);
    },
    openCodexHome: async (signal) => { await request<unknown>('/api/codex-home/open', post({}), signal); },
    subscribeArchiveUpdates: createSseSubscription(baseUrl, options.eventSourceFactory),
  };
};

const toQuery = (params: object): string => {
  const entries = Object.entries(params).filter((entry): entry is [string, string | number] => typeof entry[1] === 'string' || typeof entry[1] === 'number');
  if (entries.length === 0) return '';
  const query = new URLSearchParams(entries.map(([key, value]) => [key, String(value)]));
  return `?${query.toString()}`;
};

const createSseSubscription = (baseUrl: string, factory?: (url: string) => EventSource): ((handler: ArchiveUpdateHandler) => Promise<Unsubscribe>) => async (handler) => {
  const makeEventSource = factory ?? ((url: string) => new EventSource(url));
  if (typeof EventSource === 'undefined' && !factory) throw new SessionViewerError('transport_unavailable', 'EventSource is unavailable in this runtime.');
  const source = makeEventSource(joinUrl(baseUrl, '/api/events')) as EventSourceLike;
  const listener = (event: Event): void => {
    const message = event as MessageEvent<string>;
    try {
      const payload: unknown = JSON.parse(message.data);
      if (isArchiveUpdateBatch(payload)) handler(payload);
    } catch {
      // Malformed SSE payloads are ignored without affecting the stream.
    }
  };
  source.addEventListener('archive://updated', listener);
  source.addEventListener('message', listener);
  return (): void => {
    source.removeEventListener('archive://updated', listener);
    source.removeEventListener('message', listener);
    source.close();
  };
};
