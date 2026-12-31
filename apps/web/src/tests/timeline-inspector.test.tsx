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

  it('redacts tokens, credentials, emails, UUIDs, hex secrets, and user home paths before clipboard copy', async () => {
    const sample = {
      id: '123e4567-e89b-12d3-a456-426614174000',
      session_meta: { id: '123e4567-e89b-12d3-a456-426614174003' },
      email: 'private-contact@example.org',
      authorization: 'Bearer header.payload.signature',
      function_call: {
        arguments: {
          id: '123e4567-e89b-12d3-a456-426614174002',
          session_id: '123e4567-e89b-12d3-a456-426614174004',
        },
      },
      nested: `uuid 123e4567-e89b-12d3-a456-426614174001 hex 0123456789abcdef0123456789abcdef git https://user:pw@example.com/repo.git ${['C:', 'Users', 'alice', 'demo'].join('\\')} dev@example.com ${'sk-' + 'live1234567890abcdef'} ${'ghp_' + '1234567890abcdef'}`,
    };
    const { sanitizeClipboardText, sanitizeJsonValue } = await import('../services/redaction');
    const serialized = JSON.stringify(sanitizeJsonValue(sample));
    expect(serialized).toContain('123e4567-e89b-12d3-a456-426614174000');
    expect(serialized).toContain('123e4567-e89b-12d3-a456-426614174003');
    expect(serialized).not.toContain('123e4567-e89b-12d3-a456-426614174001');
    expect(serialized).not.toContain('123e4567-e89b-12d3-a456-426614174002');
    expect(serialized).not.toContain('123e4567-e89b-12d3-a456-426614174004');
    expect(serialized).not.toContain('0123456789abcdef0123456789abcdef');
    expect(serialized).not.toContain('private-contact@example.org');
    expect(serialized).not.toContain('header.payload.signature');
    expect(serialized).not.toContain('user:pw');
    expect(serialized).not.toContain('alice');
    expect(serialized).not.toContain('dev@example.com');
    expect(serialized).not.toContain('live1234567890abcdef');
    expect(sanitizeClipboardText('token=abc123def456')).toContain('[REDACTED]');
  });

  it('completes async lazy raw loading for truncated payloads without self-cancelling and sanitizes payload tab', async () => {
    let resolveRaw!: (value: Record<string, unknown>) => void;
    const getEventRaw = vi.fn().mockImplementation(
      () => new Promise<Record<string, unknown>>((resolve) => { resolveRaw = resolve; }),
    );
    const client = { getEventRaw } as never;
    const truncatedEvent = event({
      data: {
        email: 'leak@example.org',
        preview: 'short… [truncated 100 chars; open Raw JSON for full event]',
      },
    });
    render(<EventInspectorPanel event={truncatedEvent} sessionId="session-1" client={client} />);

    fireEvent.click(screen.getByRole('tab', { name: 'Payload' }));
    await waitFor(() => expect(getEventRaw).toHaveBeenCalledTimes(1));

    resolveRaw({
      payload: {
        email: 'leak@example.org',
        fullText: 'resolved async payload body',
      },
    });

    await waitFor(() => expect(screen.getByText(/resolved async payload body/)).toBeTruthy());
    expect(screen.queryByText(/leak@example.org/)).toBeNull();
  });

  it('displays error and recovers on retry in inline TimelineWorkspace raw JSON tab', async () => {
    const onLoadEventRaw = vi
      .fn()
      .mockRejectedValueOnce(new Error('network glitch'))
      .mockResolvedValueOnce({ ok: 'recovered raw payload' });
    render(
      <TimelineWorkspace
        summary={summary}
        events={[event({ raw: null })]}
        onLoadEventRaw={onLoadEventRaw}
      />,
    );

    fireEvent.click(screen.getByText('A compact event summary'));
    const rawTabs = screen.getAllByRole('tab', { name: 'Raw JSON' });
    const inlineRawTab = rawTabs[rawTabs.length - 1];
    expect(inlineRawTab).toBeTruthy();
    if (inlineRawTab) fireEvent.click(inlineRawTab);

    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('network glitch'));
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
    await waitFor(() => expect(screen.getByText(/recovered raw payload/)).toBeTruthy());
  });

  it('renders literal JSON null raw response as loaded instead of showing the Load button', async () => {
    const getEventRaw = vi.fn().mockResolvedValue(null);
    const client = { getEventRaw } as never;
    render(<EventInspectorPanel event={event({ id: 'evt-null' })} sessionId="session-1" client={client} />);

    fireEvent.click(screen.getByRole('tab', { name: 'Raw JSON' }));
    await waitFor(() => expect(getEventRaw).toHaveBeenCalledWith('session-1', 'evt-null', undefined));
    expect(screen.queryByRole('button', { name: 'Load Raw JSON' })).toBeNull();
    expect(screen.getByText('null')).toBeTruthy();
  });
});
