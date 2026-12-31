import { describe, expect, it } from 'vitest';
import type { CanonicalEvent } from '../types';
import { deriveActivity, deriveFileChanges, deriveFlow, deriveSwimlanes, deriveWaterfall } from '../features/visualizations/analysis';

const event = (overrides: Partial<CanonicalEvent>): CanonicalEvent => ({
  id: 'e-1', session_id: 's-1', turn_id: 't-1', ordinal: 1, timestamp: '2026-12-31T00:00:00Z', kind: 'response_item', record_type: 'response_item', payload_type: 'message', actor: 'assistant', status: 'success', tool_name: null, summary: 'hello', source: { file: 'rollout.jsonl', line: 1, byte_offset: 0 }, compatibility: 'supported', compatibility_reason: null, data: {}, extensions: {}, raw: {}, ...overrides,
});

describe('visualization derivations', () => {
  const events = [
    event({ id: 'e-1', ordinal: 1, actor: 'user', summary: 'request src/app.ts' }),
    event({ id: 'e-2', ordinal: 2, actor: 'assistant', tool_name: 'apply_patch', payload_type: 'custom_tool_call', timestamp: null, summary: '*** Update File: src/app.ts\n+new line\n-old line', data: { patch: '*** Update File: src/app.ts\n+new line\n-old line' } }),
    event({ id: 'e-3', ordinal: 4, actor: 'tool', tool_name: 'shell', kind: 'tool_call', timestamp: '2026-12-31T00:00:01Z' }),
  ];

  it('builds an ordered flow and marks skipped ordinals', () => {
    const flow = deriveFlow(events);
    expect(flow.nodes).toHaveLength(3);
    expect(flow.edges[1]?.inferred).toBe(true);
  });

  it('groups events into actor swimlanes', () => {
    const lanes = deriveSwimlanes(events);
    expect(lanes.get('assistant')).toHaveLength(1);
    expect(lanes.get('tool')).toHaveLength(1);
  });

  it('keeps tool calls without timestamps or subsequent span as ordinal-only items', () => {
    const waterfall = deriveWaterfall(events);
    expect(waterfall).toHaveLength(2);
    expect(waterfall[0]?.start).toBeNull();
    expect(waterfall[0]?.end).toBeNull();
    expect(waterfall[1]?.start).not.toBeNull();
    expect(waterfall[1]?.end).toBeNull();
  });

  it('extracts file changes from patch text', () => {
    const files = deriveFileChanges(events);
    expect(files[0]?.path).toBe('src/app.ts');
    expect(files[0]?.additions).toBe(1);
    expect(files[0]?.deletions).toBe(1);
  });

  it('aggregates activity by validated source date and groups invalid dates under unknown', () => {
    const points = deriveActivity([
      ...events,
      event({ id: 'e-bad-date', ordinal: 5, timestamp: 'not-a-valid-date', tool_name: null }),
    ]);
    expect(points).toEqual([
      { date: '2026-12-31', count: 2, errors: 0, tools: 1, firstEventId: 'e-1' },
      { date: 'unknown', count: 2, errors: 0, tools: 1, firstEventId: 'e-2' },
    ]);
  });
});
