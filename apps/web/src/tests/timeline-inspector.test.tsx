import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { CanonicalEvent, SessionSummary, SubagentLink } from '../types';
import { TimelineWorkspace } from '../features/timeline';
import { EventInspectorPanel } from '../features/inspector';
import { MultiAgentPanel, selectLinkedSubagents } from '../features/agents';

const summary: SessionSummary = {
  id: 'session-1', title: 'Fixture session', cwd_display: '/tmp', model: 'gpt-test', status: 'active',
  started_at: null, updated_at: null, event_count: 3, tool_calls: 1, errors: 1,
  token_total: null, token_input: null, token_output: null, source_file: 'rollout.jsonl', compatibility: 'supported',
};

const event = (overrides: Partial<CanonicalEvent> = {}): CanonicalEvent => ({
  id: 'event-1', session_id: 'session-1', turn_id: null, ordinal: 1, timestamp: '2026-01-01T00:00:00Z',
  kind: 'message', record_type: null, payload_type: null, actor: 'assistant', status: 'success', tool_name: null,
  summary: 'A compact event summary', source: { file: 'rollout.jsonl', line: 4, byte_offset: 120 },
  compatibility: 'supported', compatibility_reason: null, data: {}, extensions: {}, raw: { summary: 'raw' }, ...overrides,
});

describe('timeline and inspector features', () => {
  it('renders virtualized event rows and preserves Unknown token totals', () => {
    render(<TimelineWorkspace summary={summary} events={[event(), event({ id: 'event-2', ordinal: 2, status: 'retry', compatibility: 'parse-error', summary: 'retry row' })]} />);
    expect(screen.getAllByText('Unknown').length).toBeGreaterThan(0);
    expect(screen.getByText('A compact event summary')).toBeTruthy();
    expect(screen.getByText('retry row')).toBeTruthy();
    expect(screen.getByText('parse-error')).toBeTruthy();
  });

  it('loads raw JSON only after the Raw JSON tab is opened and resets on event switch', async () => {
    const getEventRaw = vi.fn().mockResolvedValue({ secret: 'value' });
    const client = { getEventRaw } as never;
    const { rerender } = render(<EventInspectorPanel event={event()} sessionId="session-1" client={client} />);
    expect(getEventRaw).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('tab', { name: 'Raw JSON' }));
    await waitFor(() => expect(getEventRaw).toHaveBeenCalledWith('session-1', 'event-1', undefined));
    rerender(<EventInspectorPanel event={event({ id: 'event-2' })} sessionId="session-1" client={client} />);
    await waitFor(() => expect(getEventRaw).toHaveBeenCalledWith('session-1', 'event-2', undefined));
  });

  it('offers an expand action for long summaries', () => {
    const long = 'x'.repeat(20_001);
    render(<TimelineWorkspace summary={summary} events={[event({ summary: long })]} />);
    expect(screen.getByRole('button', { name: /Expand remaining/ })).toBeTruthy();
  });

  it('selects linked subagents and navigates to their spawn event', () => {
    const link: SubagentLink = { session_id: 'child-1', parent_session_id: 'session-1', spawn_event_id: 'spawn-1', title: 'Child', status: 'active' };
    expect(selectLinkedSubagents([link], 'session-1')).toEqual([link]);
    const onSelectSession = vi.fn();
    const onJumpToEvent = vi.fn();
    render(<MultiAgentPanel links={[link]} events={[event({ id: 'spawn-1', kind: 'spawn' })]} sessionId="session-1" onSelectSession={onSelectSession} onJumpToEvent={onJumpToEvent} />);
    fireEvent.click(screen.getByRole('button', { name: /Child/ }));
    expect(onSelectSession).toHaveBeenCalledWith('child-1');
    fireEvent.click(screen.getByRole('button', { name: /spawn-1/ }));
    expect(onJumpToEvent).toHaveBeenCalledWith('spawn-1');
  });
});
