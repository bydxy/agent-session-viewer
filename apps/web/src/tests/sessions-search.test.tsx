import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import { SessionSidebar } from '../features/sessions';
import { GlobalSearchPanel } from '../features/search';
import { createInMemorySessionViewerClient } from '../services/memory';
import type { CanonicalEvent, SearchSessionsResult, SessionDetailPage, SessionSummary } from '../types';

const session = (overrides: Partial<SessionSummary> = {}): SessionSummary => ({
  id: 'session-1', title: 'Build viewer', cwd_display: 'E:/work', model: 'gpt', status: 'completed',
  started_at: '2026-12-30T10:00:00Z', updated_at: '2026-12-30T11:00:00Z', event_count: 2, tool_calls: 1,
  errors: 0, token_total: 10, token_input: 5, token_output: 5, source_file: 'rollout.jsonl', compatibility: 'supported', ...overrides,
});

const event = (overrides: Partial<CanonicalEvent> = {}): CanonicalEvent => ({
  id: 'event-1', session_id: 'session-1', turn_id: null, ordinal: 4, timestamp: '2026-12-30T10:01:00Z',
  kind: 'tool', record_type: 'tool', payload_type: 'text', actor: 'assistant', status: 'success', tool_name: 'shell',
  summary: 'npm test completed', source: { file: 'rollout.jsonl', line: 12, byte_offset: 345 }, compatibility: 'supported',
  compatibility_reason: null, data: {}, extensions: {}, raw: {}, ...overrides,
});

const detail = (overrides: Partial<SessionDetailPage> = {}): SessionDetailPage => ({
  summary: session(), events: [event()], total_events: 1, offset: 0, has_more: false, subagents: [], ...overrides,
});

describe('SessionSidebar', () => {
  it('shows a backend error with retry instead of pretending the list is empty', async () => {
    const client = createInMemorySessionViewerClient();
    client.listSessions = vi.fn(async () => { throw new Error('permission denied'); });
    render(<SessionSidebar client={client} />);
    expect((await screen.findByRole('alert')).textContent).toContain('permission denied');
    expect(screen.getByRole('button', { name: 'Retry' })).toBeTruthy();
    expect(screen.queryByText('No sessions')).toBeNull();
  });

  it('shows the cold-start CODEX_HOME selection and read-only message', async () => {
    const client = createInMemorySessionViewerClient({ appState: {
      version: 'test', platform: 'memory', codex_home_display: null, indexing_in_progress: false,
      diagnostics: { codex_home_display: null, index_db_ready: false, indexed_sessions: 0, indexed_events: 0, parse_errors: 0, unknown_events: 0, last_error: null, parser_version: 'test' },
    } });
    render(<SessionSidebar client={client} />);
    expect(await screen.findByRole('button', { name: 'Select CODEX_HOME' })).toBeTruthy();
    expect(screen.getAllByText(/Read-Only/).length).toBeGreaterThan(0);
  });

  it('filters sessions by status and query', async () => {
    const client = createInMemorySessionViewerClient({ sessions: [session(), session({ id: 'session-2', title: 'Deploy service', status: 'error' })] });
    render(<SessionSidebar client={client} />);
    expect(await screen.findByText('Build viewer')).toBeTruthy();
    expect(screen.getByText('Deploy service')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: 'Error' }));
    expect(screen.queryByText('Build viewer')).toBeNull();
    expect(screen.getByText('Deploy service')).toBeTruthy();
    fireEvent.change(screen.getByRole('textbox', { name: 'Search sessions' }), { target: { value: 'missing' } });
    expect(screen.getByText('No matching sessions')).toBeTruthy();
  });
});

describe('GlobalSearchPanel', () => {
  it('discards a stale response and dispatches exact hit identity', async () => {
    const client = createInMemorySessionViewerClient({ details: [detail()] });
    let releaseFirst: (() => void) | undefined;
    client.searchSessions = vi.fn((params): Promise<SearchSessionsResult> => {
      if (params.query === 'old') return new Promise<SearchSessionsResult>((resolve) => { releaseFirst = () => resolve({ hits: [{ session_id: 'old-session', event_id: 'old-event', ordinal: 1, timestamp: null, actor: 'user', kind: 'message', snippet: 'old', source: { file: 'old', line: 1, byte_offset: 2 }, compatibility: 'unknown' }], total: 1, next_cursor: null }); });
      return Promise.resolve({ hits: [{ session_id: 'session-1', event_id: 'event-1', ordinal: 4, timestamp: null, actor: 'assistant', kind: 'tool', snippet: 'npm test completed', source: { file: 'rollout.jsonl', line: 12, byte_offset: 345 }, compatibility: 'supported' }], total: 1, next_cursor: null });
    });
    const onSelectHit = vi.fn();
    render(<GlobalSearchPanel client={client} onSelectHit={onSelectHit} debounceMs={0} />);
    fireEvent.change(screen.getByRole('textbox', { name: 'Search sessions' }), { target: { value: 'old' } });
    fireEvent.change(screen.getByRole('textbox', { name: 'Search sessions' }), { target: { value: 'new' } });
    window.setTimeout(() => releaseFirst?.(), 100);
    expect(await screen.findByText('npm test completed')).toBeTruthy();
    releaseFirst?.();
    await waitFor(() => expect(screen.queryByText('old')).toBeNull());
    fireEvent.click(screen.getByRole('button', { name: /npm test completed/ }));
    expect(onSelectHit).toHaveBeenCalledWith('session-1', 'event-1', 4);
  });
});

describe('feature stylesheet guard', () => {
  it('keeps feature styles token based', async () => {
    const files = ['apps/web/src/features/sessions/sessions.css', 'apps/web/src/features/search/search.css'];
    for (const file of files) {
      const text = readFileSync(file, 'utf-8');
      expect(text).not.toMatch(/#[0-9a-f]{3,8}|rgba?\(|hsla?\(/i);
    }
  });
});
