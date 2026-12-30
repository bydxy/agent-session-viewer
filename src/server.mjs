import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { createServer } from 'node:http';
import { homedir } from 'node:os';
import { basename, dirname, extname, relative, resolve, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  discoverCodexSources,
  readJsonlSource,
  readSessionIndex,
} from './core/codex-reader.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const webRoot = resolve(here, 'web');
const host = process.env.AGENT_SESSION_HOST || '127.0.0.1';
const port = Number.parseInt(process.env.AGENT_SESSION_PORT || '4317', 10);
const codexHome = resolve(process.env.CODEX_HOME || process.env.AGENT_CODEX_HOME || join(homedir(), '.codex'));
const CACHE_TTL_MS = 10000;
let archiveCache = null;
let archiveScanPromise = null;

function firstDefined(...values) {
  return values.find((value) => value !== undefined && value !== null && value !== '');
}

function text(value, fallback = '') {
  if (typeof value === 'string') return value;
  if (typeof value === 'number' || typeof value === 'boolean') return String(value);
  return fallback;
}

function redactPath(value) {
  if (!value) return '';
  const clean = String(value).replaceAll('\\', '/');
  if (clean.startsWith('…/')) return clean;
  const parts = clean.split('/').filter(Boolean);
  if (!parts.length) return '';
  return `…/${parts.at(-1)}`;
}

function sanitizeValue(value, key = '') {
  if (value === null || value === undefined) return value;
  if (/^(cwd|working_directory|path|file_path|source_file|git_remote)$/i.test(key)) {
    return typeof value === 'string' ? redactPath(value) : '[redacted]';
  }
  if (/^(password|secret|api_key|access_token|authorization)$/i.test(key)) return '[redacted]';
  if (Array.isArray(value)) return value.map((item) => sanitizeValue(item, key));
  if (typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([childKey, childValue]) => [childKey, sanitizeValue(childValue, childKey)]));
  }
  return value;
}

function compactText(value, max = 300) {
  if (typeof value === 'string') return value.length > max ? `${value.slice(0, max - 1)}…` : value;
  if (value === undefined || value === null) return '';
  try {
    const output = JSON.stringify(value);
    return output.length > max ? `${output.slice(0, max - 1)}…` : output;
  } catch {
    return '';
  }
}

function payloadValue(event, ...keys) {
  const payload = event?.data && typeof event.data === 'object' ? event.data : {};
  for (const key of keys) {
    const value = payload[key] ?? event?.[key];
    if (value !== undefined && value !== null && value !== '') return value;
  }
  return undefined;
}

function eventStatus(event) {
  const kind = `${event.kind || ''} ${event.payloadType || ''}`.toLowerCase();
  const payloadStatus = text(payloadValue(event, 'status', 'state')).toLowerCase();
  if (payloadStatus) return payloadStatus;
  if (event.kind === 'parse_error' || /error|fail|exception|cancel/.test(kind)) return 'error';
  if (/task_complete|complete|success|done|result|finish/.test(kind)) return 'success';
  if (/retry|recover/.test(kind)) return 'retry';
  if (/task_started|start|running|call/.test(kind)) return 'running';
  return 'neutral';
}

function eventTool(event) {
  const value = payloadValue(event, 'name', 'tool_name', 'tool', 'namespace', 'command');
  return value ? text(value) : null;
}

function normalizeEvent(event, index) {
  const content = firstDefined(
    payloadValue(event, 'content', 'message', 'text', 'summary', 'result', 'output', 'arguments'),
    sanitizeValue(event.data),
  );
  const tool = eventTool(event);
  return {
    id: text(payloadValue(event, 'id', 'event_id', 'call_id'), `event-${index + 1}`),
    ordinal: Number.isInteger(event.ordinal) ? event.ordinal : index,
    timestamp: event.timestamp || null,
    kind: event.payloadType ? `${event.kind}:${event.payloadType}` : event.kind,
    status: eventStatus(event),
    actor: text(payloadValue(event, 'role', 'actor', 'source'), 'system'),
    tool,
    title: tool || text(event.payloadType || event.kind, 'event').replaceAll('_', ' '),
    summary: compactText(content),
    source: event.source ? { line: event.source.line, byteOffset: event.source.byteOffset } : null,
    compatibility: event.compatibility,
    raw: sanitizeValue(event.raw ?? event),
  };
}

function sessionIdFromFile(filePath) {
  return `rollout-${basename(filePath).replace(/\.jsonl(?:\.zst)?$/i, '')}`;
}

function sessionStatus(events) {
  if (events.some((event) => event.status === 'error')) return 'error';
  if (events.some((event) => event.status === 'running')) return 'active';
  if (events.some((event) => event.status === 'success')) return 'complete';
  return 'observed';
}

function maxTimestamp(values) {
  return values.filter(Boolean).map(String).sort().at(-1) || null;
}

function createSession(id, indexData = null) {
  return {
    id,
    title: text(firstDefined(indexData?.thread_name, indexData?.name, indexData?.title), 'Untitled session'),
    cwd: redactPath(text(firstDefined(indexData?.cwd, indexData?.working_directory))),
    model: text(indexData?.model),
    source: 'Codex',
    status: 'observed',
    startedAt: null,
    updatedAt: indexData?.updated_at || null,
    eventCount: 0,
    toolCalls: 0,
    errors: 0,
    tokenUsage: null,
    path: null,
    events: [],
  };
}

async function scanArchive() {
  const sources = await discoverCodexSources(codexHome);
  const indexById = new Map();
  const diagnostics = [];
  for (const source of sources.sessionIndex) {
    try {
      for await (const entry of readSessionIndex(source)) {
        if (entry.kind === 'session_index_entry' && entry.sessionId) indexById.set(entry.sessionId, entry.data || {});
        if (entry.kind === 'parse_error') diagnostics.push({ kind: 'parse_error', source: 'session-index', line: entry.source.line });
      }
    } catch (error) {
      diagnostics.push({ kind: 'source_error', source: 'session-index', error: 'source-read-failed' });
    }
  }

  const sessions = new Map();
  const addSession = (id) => {
    if (!sessions.has(id)) sessions.set(id, createSession(id, indexById.get(id)));
    return sessions.get(id);
  };
  for (const [id] of indexById) addSession(id);

  for (const source of sources.rollouts) {
    const rawEvents = [];
    try {
      for await (const event of readJsonlSource(source)) rawEvents.push(event);
    } catch (error) {
      diagnostics.push({ kind: 'source_error', source: redactPath(source.path), error: 'source-read-failed' });
      continue;
    }
    const detectedId = rawEvents.find((event) => event.sessionId)?.sessionId || sessionIdFromFile(source.path);
    const session = addSession(detectedId);
    const metadata = rawEvents.find((event) => event.kind === 'session_meta')?.data;
    if (metadata) {
      session.cwd = redactPath(text(firstDefined(metadata.cwd, metadata.working_directory), session.cwd));
      session.model = text(firstDefined(metadata.model, metadata.model_name), session.model);
      session.title = text(firstDefined(metadata.thread_name, metadata.title), session.title);
    }
    session.path = redactPath(source.path);
    session.cwd = redactPath(session.cwd);
    const events = rawEvents.map(normalizeEvent);
    session.events.push(...events);
    session.eventCount = session.events.length;
    session.toolCalls = session.events.filter((event) => event.tool || /tool|command|call/i.test(event.kind)).length;
    session.errors = session.events.filter((event) => event.status === 'error').length;
    session.status = sessionStatus(session.events);
    session.startedAt = session.startedAt || events.find((event) => event.timestamp)?.timestamp || null;
    session.updatedAt = maxTimestamp([session.updatedAt, ...events.map((event) => event.timestamp)]);
    const tokenEvent = rawEvents.find((event) => event.payloadType === 'token_count');
    session.tokenUsage = tokenEvent?.data?.info?.total_token_usage || tokenEvent?.data?.total_token_usage || session.tokenUsage;
  }

  const output = [...sessions.values()];
  for (const session of output) {
    session.events.sort((a, b) => (a.ordinal ?? 0) - (b.ordinal ?? 0));
    session.eventCount = session.events.length;
  }
  output.sort((a, b) => String(b.updatedAt || b.startedAt || '').localeCompare(String(a.updatedAt || a.startedAt || '')));
  return { sessions: output, sources, diagnostics, scannedAt: new Date().toISOString() };
}

async function getArchive({ allowScan = true } = {}) {
  const now = Date.now();
  if (archiveCache && now - archiveCache.cachedAt < CACHE_TTL_MS) return archiveCache.value;
  if (!allowScan) {
    if (!archiveScanPromise) {
      archiveScanPromise = scanArchive().then((value) => {
        archiveCache = { value, cachedAt: Date.now() };
        return value;
      }).finally(() => { archiveScanPromise = null; });
    }
    return archiveCache?.value || { sessions: [], sources: { unsupported: [], sessionIndex: [], rollouts: [] }, diagnostics: [], scannedAt: new Date().toISOString() };
  }
  if (!archiveScanPromise) {
    archiveScanPromise = scanArchive().then((value) => {
      archiveCache = { value, cachedAt: Date.now() };
      return value;
    }).finally(() => { archiveScanPromise = null; });
  }
  return archiveScanPromise;
}

async function scanIndexArchive() {
  const sources = await discoverCodexSources(codexHome);
  if (!sources.sessionIndex.length) return null;
  const sessions = [];
  const diagnostics = [];
  for (const source of sources.sessionIndex) {
    try {
      for await (const entry of readSessionIndex(source)) {
        if (entry.kind !== 'session_index_entry' || !entry.sessionId) {
          if (entry.kind === 'parse_error') diagnostics.push({ kind: 'parse_error', source: 'session-index', line: entry.source.line });
          continue;
        }
        const data = entry.data || {};
        sessions.push({
          ...createSession(entry.sessionId, data),
          status: 'indexed',
          updatedAt: data.updated_at || null,
        });
      }
    } catch (error) {
      diagnostics.push({ kind: 'source_error', source: 'session-index', error: 'source-read-failed' });
    }
  }
  sessions.sort((a, b) => String(b.updatedAt || '').localeCompare(String(a.updatedAt || '')));
  return { sessions, sources, diagnostics, scannedAt: new Date().toISOString(), indexOnly: true };
}

function sessionSummary(session) {
  const { events, path, ...summary } = session;
  return summary;
}

async function jsonResponse(response, status, body) {
  response.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Cache-Control': 'no-store',
    'X-Content-Type-Options': 'nosniff',
  });
  response.end(JSON.stringify(body));
}

function contentType(filePath) {
  return {
    '.html': 'text/html; charset=utf-8',
    '.js': 'text/javascript; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.svg': 'image/svg+xml',
    '.png': 'image/png',
    '.ico': 'image/x-icon',
  }[extname(filePath).toLowerCase()] || 'application/octet-stream';
}

async function serveStatic(response, pathname) {
  const requested = pathname === '/' ? '/index.html' : pathname;
  const target = resolve(webRoot, `.${requested}`);
  const rel = relative(webRoot, target);
  if (rel.startsWith('..') || rel.includes(`..${'\\'}`) || rel.includes(`..${'/'}`)) {
    await jsonResponse(response, 404, { error: 'Not found' });
    return;
  }
  try {
    const info = await stat(target);
    if (!info.isFile()) throw new Error('Not a file');
    response.writeHead(200, { 'Content-Type': contentType(target), 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff' });
    createReadStream(target).pipe(response);
  } catch {
    await jsonResponse(response, 404, { error: 'Not found' });
  }
}

async function handle(request, response) {
  const requestUrl = new URL(request.url || '/', `http://${host}:${port}`);
  let pathname;
  try {
    pathname = decodeURIComponent(requestUrl.pathname);
  } catch {
    await jsonResponse(response, 400, { error: 'Bad request' });
    return;
  }
  if (request.method !== 'GET') {
    await jsonResponse(response, 405, { error: 'Method not allowed' });
    return;
  }
  if (pathname === '/api/health') {
    const archive = archiveCache?.value || await scanIndexArchive() || await getArchive({ allowScan: false });
    void getArchive().catch(() => {});
    await jsonResponse(response, 200, {
      ok: true,
      service: 'agent-session-viewer',
      readerAvailable: true,
      codexHomeConfigured: Boolean(process.env.CODEX_HOME || process.env.AGENT_CODEX_HOME),
      sessionCount: archive.sessions.length,
      unsupportedSourceCount: archive.sources.unsupported.length,
      pollIntervalMs: 4000,
    });
    return;
  }
  if (pathname === '/api/sessions') {
    const archive = archiveCache?.value || await scanIndexArchive() || await getArchive();
    void getArchive().catch(() => {});
    const query = (requestUrl.searchParams.get('q') || '').trim().toLowerCase();
    const filtered = query
      ? archive.sessions.filter((session) => [session.title, session.cwd, session.model, session.status, session.source].join(' ').toLowerCase().includes(query))
      : archive.sessions;
    const limit = Math.min(Math.max(Number.parseInt(requestUrl.searchParams.get('limit') || '200', 10) || 200, 1), 1000);
    await jsonResponse(response, 200, {
      sessions: filtered.slice(0, limit).map(sessionSummary),
      total: filtered.length,
      scannedAt: archive.scannedAt,
      indexOnly: Boolean(archive.indexOnly),
      unsupportedSources: archive.sources.unsupported.map((source) => ({ format: source.format, kind: source.kind, status: source.status })),
      diagnostics: archive.diagnostics,
    });
    return;
  }
  const match = pathname.match(/^\/api\/sessions\/([^/]+)$/);
  if (match) {
    if (!archiveCache?.value) {
      const indexed = await scanIndexArchive();
      const indexedSession = indexed?.sessions.find((item) => item.id === match[1]);
      if (indexedSession) {
        void getArchive().catch(() => {});
        await jsonResponse(response, 200, { ...indexedSession, indexOnly: true, indexing: true });
        return;
      }
    }
    const archive = await getArchive();
    const session = archive.sessions.find((item) => item.id === match[1]);
    if (!session) {
      await jsonResponse(response, 404, { error: 'Session not found' });
      return;
    }
    await jsonResponse(response, 200, session);
    return;
  }
  if (pathname.startsWith('/api/')) {
    await jsonResponse(response, 404, { error: 'API route not found' });
    return;
  }
  await serveStatic(response, pathname);
}

export function createAppServer() {
  return createServer((request, response) => {
    handle(request, response).catch(() => {
      jsonResponse(response, 500, { error: 'Internal server error' });
    });
  });
}

if (fileURLToPath(import.meta.url) === resolve(process.argv[1] || '')) {
  const server = createAppServer();
  server.listen(port, host, () => {
    console.log(`Agent Session Viewer listening at http://${host}:${port}`);
    console.log(`Codex home: ${codexHome}`);
  });
}
