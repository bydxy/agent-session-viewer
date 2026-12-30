import { useState } from 'react';
import { Table, Tabs, Button } from '@asv/ui';
import type { CanonicalEvent, JsonValue, SessionDetailPage, StatsOverview } from '../../types';
import './analytics.css';

export interface FileChangeSummary {
  path: string;
  patch_count: number;
  write_count: number;
  session_ids: string[];
  event_ids: string[];
}

const isRecord = (value: JsonValue | undefined): value is { readonly [key: string]: JsonValue } => typeof value === 'object' && value !== null && !Array.isArray(value);

const stringsFromValue = (value: JsonValue, keyHint = ''): string[] => {
  if (typeof value === 'string') return keyHint.toLowerCase().includes('path') || keyHint.toLowerCase().includes('file') ? [value] : [];
  if (Array.isArray(value)) return value.flatMap((entry) => stringsFromValue(entry, keyHint));
  if (!isRecord(value)) return [];
  return Object.entries(value).flatMap(([key, entry]) => stringsFromValue(entry, key));
};

const patchPaths = (event: CanonicalEvent): string[] => {
  const text = JSON.stringify(event.data) + '\n' + JSON.stringify(event.raw) + '\n' + event.summary;
  const matches = Array.from(text.matchAll(/\*\*\*\s+(?:Update|Add|Delete) File:\s*([^\r\n]+)/g)).map((match) => match[1]?.replace(/\\n.*$/, '').trim()).filter((path): path is string => Boolean(path));
  return Array.from(new Set(matches));
};

const eventPaths = (event: CanonicalEvent): string[] => {
  const tool = event.tool_name?.toLowerCase() ?? '';
  const isPatch = tool === 'apply_patch' || event.summary.includes('*** Begin Patch');
  const extracted = stringsFromValue(event.data).concat(stringsFromValue(event.raw));
  const paths = isPatch ? patchPaths(event) : extracted.filter((path) => /[\\/]/.test(path) || /\.[a-z0-9]{1,8}$/i.test(path));
  return Array.from(new Set(paths.map((path) => path.trim()).filter(Boolean)));
};

/** Derive a compact, deterministic file-change index without executing event payloads. */
export const selectFileChanges = (events: CanonicalEvent[]): FileChangeSummary[] => {
  const changes = new Map<string, FileChangeSummary>();
  for (const event of events) {
    const tool = event.tool_name?.toLowerCase() ?? '';
    const isPatch = tool === 'apply_patch' || event.summary.includes('*** Begin Patch');
    const isWrite = !isPatch && /write|create|edit|delete|move|rename|replace/.test(tool);
    if (!isPatch && !isWrite) continue;
    for (const path of eventPaths(event)) {
      const current = changes.get(path) ?? { path, patch_count: 0, write_count: 0, session_ids: [], event_ids: [] };
      if (isPatch) current.patch_count += 1;
      if (isWrite) current.write_count += 1;
      if (!current.session_ids.includes(event.session_id)) current.session_ids.push(event.session_id);
      if (!current.event_ids.includes(event.id)) current.event_ids.push(event.id);
      changes.set(path, current);
    }
  }
  return [...changes.values()].sort((left, right) => left.path.localeCompare(right.path));
};

export interface AnalyticsDashboardProps {
  stats: StatsOverview;
  activeSession?: SessionDetailPage | null;
  onEventJump?: (sessionId: string, eventId: string) => void;
}

const formatTokens = (value: number | null): string => value === null ? 'Unknown' : value.toLocaleString();

export function AnalyticsDashboard({ stats, activeSession, onEventJump }: AnalyticsDashboardProps): React.JSX.Element {
  const [tab, setTab] = useState('models');
  const changes = selectFileChanges(activeSession?.events ?? []);
  const totalTokens = stats.token_total === null ? `Unknown (${stats.unknown_token_sessions} sessions without usage)` : stats.token_total.toLocaleString();
  return <section className="asv-analytics" aria-label="Analytics dashboard">
    <div className="asv-analytics-head"><div><p className="asv-eyebrow">Session analytics</p><h1>Analytics</h1></div><span className="asv-analytics-scope">{activeSession ? `Active session · ${activeSession.summary.id}` : 'All indexed sessions'}</span></div>
    <div className="asv-analytics-kpis">
      <article><span>Total Sessions</span><strong>{stats.total_sessions.toLocaleString()}</strong></article>
      <article><span>Total Events</span><strong>{stats.total_events.toLocaleString()}</strong></article>
      <article><span>Errors</span><strong>{stats.total_errors.toLocaleString()}</strong></article>
      <article><span>Total Tokens</span><strong>{totalTokens}</strong></article>
    </div>
    <Tabs items={[{ id: 'models', label: 'Model usage' }, { id: 'tools', label: 'Tool calls' }, { id: 'files', label: 'File changes' }]} value={tab} onChange={setTab} />
    <div className="asv-analytics-panel">
      {tab === 'models' ? <Table columns={[
        { key: 'model', header: 'Model' }, { key: 'sessions', header: 'Sessions', numeric: true },
        { key: 'token_input', header: 'Input tokens', numeric: true, render: (row) => formatTokens(row.token_input) },
        { key: 'token_output', header: 'Output tokens', numeric: true, render: (row) => formatTokens(row.token_output) },
        { key: 'token_total', header: 'Total tokens', numeric: true, render: (row) => formatTokens(row.token_total) },
      ]} rows={stats.models} getKey={(row) => row.model} /> : null}
      {tab === 'tools' ? <Table columns={[
        { key: 'tool_name', header: 'Tool' }, { key: 'calls', header: 'Calls', numeric: true },
        { key: 'errors', header: 'Errors', numeric: true },
        { key: 'error_rate', header: 'Error rate', numeric: true, render: (row) => row.calls === 0 ? '0%' : `${Math.round((row.errors / row.calls) * 100)}%` },
      ]} rows={stats.tools} getKey={(row) => row.tool_name} /> : null}
      {tab === 'files' ? <Table columns={[
        { key: 'path', header: 'Changed file' }, { key: 'patch_count', header: 'Patches', numeric: true }, { key: 'write_count', header: 'Writes', numeric: true },
        { key: 'jump', header: 'Session / event', render: (row) => <span className="asv-file-jumps">{row.event_ids.map((eventId, index) => <Button key={eventId} size="sm" variant="ghost" onClick={() => onEventJump?.(row.session_ids[index] ?? '', eventId)}>#{eventId}</Button>)}</span> },
      ]} rows={changes} getKey={(row) => row.path} /> : null}
      {tab === 'files' && changes.length === 0 ? <p className="asv-empty">No file changes found in the active session.</p> : null}
    </div>
  </section>;
}
