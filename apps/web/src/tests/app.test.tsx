// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { App } from '../App';
import { createInMemorySessionViewerClient } from '../services/memory';
import type { CanonicalEvent, SessionSummary } from '../types';

const session: SessionSummary = {
  id: 'app-session-1',
  title: 'Desktop integration session',
  cwd_display: '<USER_HOME>/workspace/project',
  model: 'gpt-test',
  status: 'active',
  started_at: '2026-05-01T09:00:00Z',
  updated_at: '2026-05-01T09:02:00Z',
  event_count: 2,
  tool_calls: 1,
  errors: 0,
  token_total: 100,
  token_input: 60,
  token_output: 40,
  source_file: 'sessions/2026/05/01/rollout.jsonl',
  compatibility: 'supported',
};

const events: CanonicalEvent[] = [
  {
    id: 'app-evt-1',
    session_id: session.id,
    turn_id: 'turn-1',
    ordinal: 0,
    timestamp: '2026-05-01T09:00:00Z',
    kind: 'response_item',
    record_type: 'response_item',
    payload_type: 'message',
    actor: 'user',
    status: 'success',
    tool_name: null,
    summary: 'Verify full workbench integration',
    source: { file: session.source_file, line: 2, byte_offset: 120 },
    compatibility: 'supported',
    compatibility_reason: null,
    data: { role: 'user' },
    extensions: {},
    raw: { text: 'Verify full workbench integration' },
  },
  {
    id: 'app-evt-2',
    session_id: session.id,
    turn_id: 'turn-1',
    ordinal: 1,
    timestamp: '2026-05-01T09:01:00Z',
    kind: 'response_item',
    record_type: 'response_item',
    payload_type: 'custom_tool_call',
    actor: 'assistant',
    status: 'success',
    tool_name: 'exec_command',
    summary: 'exec_command: cargo test',
    source: { file: session.source_file, line: 3, byte_offset: 240 },
    compatibility: 'supported',
    compatibility_reason: null,
    data: { command: 'cargo test' },
    extensions: {},
    raw: { command: 'cargo test' },
  },
];

describe('App integrated workbench', () => {
  it('renders sessions, timeline, inspector, analytics, settings, and export flows', async () => {
    const client = createInMemorySessionViewerClient({
      sessions: [session],
      details: [{ summary: session, events, total_events: events.length, offset: 0, has_more: false, subagents: [] }],
      stats: {
        total_sessions: 1,
        total_events: 2,
        total_errors: 0,
        token_input: 60,
        token_output: 40,
        token_total: 100,
        unknown_token_sessions: 0,
        models: [{ model: 'gpt-test', sessions: 1, token_input: 60, token_output: 40, token_total: 100 }],
        tools: [{ tool_name: 'exec_command', calls: 1, errors: 0 }],
      },
    });
    const exportSpy = vi.spyOn(client, 'exportSession');

    render(<App client={client} />);

    await waitFor(() => expect(screen.getAllByText('Verify full workbench integration').length).toBeGreaterThanOrEqual(1));
    expect(screen.getByText('Inspector · #0')).toBeTruthy();
    expect(screen.getByRole('contentinfo', { name: 'Read-Only' })).toBeTruthy();
    const promptSpy = vi.spyOn(window, 'prompt').mockReturnValue('Renamed project');
    const projectTreeItem = screen.getAllByRole('treeitem').find((item) => item.textContent?.trim().toLowerCase().startsWith('project'));
    expect(projectTreeItem).toBeTruthy();
    fireEvent.doubleClick(projectTreeItem!);
    expect(screen.getByText('Renamed project')).toBeTruthy();
    promptSpy.mockRestore();

    fireEvent.click(screen.getByRole('tab', { name: 'Analytics' }));
    await waitFor(() => expect(screen.getByText('Model usage')).toBeTruthy());

    fireEvent.click(screen.getByRole('button', { name: 'Export session' }));
    await waitFor(() => expect(screen.getByText(/review the redacted preview manually/i)).toBeTruthy());
    expect(exportSpy).not.toHaveBeenCalled();

    const exportDialog = screen.getByRole('dialog');
    fireEvent.click(within(exportDialog).getByRole('button', { name: 'Cancel' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open settings' }));
    await waitFor(() => expect(screen.getByLabelText('Settings panel')).toBeTruthy());
  });

  it('requires explicit user action before opening sample preview when no backend exists', async () => {
    render(<App />);
    expect(screen.getByText('Local backend required')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Preview Built-in Sample' }));
    await waitFor(() => expect(screen.getByText('Sample fixture preview')).toBeTruthy());
    await waitFor(() => expect(screen.getByText('Inspector · #0')).toBeTruthy());
  });

  it('defaults to English and toggles UI language to Simplified Chinese cleanly', async () => {
    localStorage.clear();
    const client = createInMemorySessionViewerClient({
      sessions: [session],
      details: [{ summary: session, events, total_events: events.length, offset: 0, has_more: false, subagents: [] }],
    });
    render(<App client={client} />);
    await waitFor(() => expect(screen.getByRole('tab', { name: 'Timeline' })).toBeTruthy());
    expect(document.documentElement.lang).toBe('en');

    fireEvent.click(screen.getByRole('button', { name: /Switch language|语言/i }));
    await waitFor(() => expect(screen.getByRole('tab', { name: '时间线' })).toBeTruthy());
    expect(screen.getByRole('button', { name: '打开设置' })).toBeTruthy();
    expect(screen.getByText('设置')).toBeTruthy();
    expect(document.documentElement.lang).toBe('zh-CN');

    fireEvent.click(screen.getByRole('button', { name: '打开设置' }));
    await waitFor(() => expect(screen.getByText('语言')).toBeTruthy());
  });

  it('uses a matching 500-event page size for detail pagination forward and backward', async () => {
    localStorage.clear();
    const pagedEvents: CanonicalEvent[] = Array.from({ length: 505 }, (_, index) => ({
      ...events[0]!,
      id: `page-evt-${index}`,
      ordinal: index,
    }));
    const client = createInMemorySessionViewerClient({
      sessions: [{ ...session, event_count: pagedEvents.length }],
      details: [{ summary: { ...session, event_count: pagedEvents.length }, events: pagedEvents, total_events: pagedEvents.length, offset: 0, has_more: true, subagents: [] }],
    });
    const detailSpy = vi.spyOn(client, 'getSessionDetail');
    render(<App client={client} />);

    await waitFor(() => expect(detailSpy).toHaveBeenCalledWith(
      expect.objectContaining({ session_id: session.id, offset: 0, limit: 500 }),
      expect.any(AbortSignal),
    ));

    const loadMore = await screen.findByRole('button', { name: 'Load More' });
    fireEvent.click(loadMore);
    await waitFor(() => expect(detailSpy).toHaveBeenCalledWith(
      expect.objectContaining({ session_id: session.id, offset: 500, limit: 500 }),
      expect.any(AbortSignal),
    ));

    const loadOlder = await screen.findByRole('button', { name: 'Load Older' });
    fireEvent.click(loadOlder);
    await waitFor(() => expect(detailSpy).toHaveBeenLastCalledWith(
      expect.objectContaining({ session_id: session.id, offset: 0, limit: 500 }),
      expect.any(AbortSignal),
    ));
  });
});
