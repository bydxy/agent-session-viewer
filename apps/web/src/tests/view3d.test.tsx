// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { projectCanonicalEvents } from '@asv/ui/timeline3d';
import type { CanonicalEvent } from '../types';
import { Timeline3DView } from '../features/view3d';

const event = (id: string, ordinal: number, actor = 'assistant'): CanonicalEvent => ({
  id,
  session_id: 'session-1',
  turn_id: ordinal < 3 ? 'turn-1' : 'turn-2',
  ordinal,
  timestamp: null,
  kind: 'message',
  record_type: null,
  payload_type: null,
  actor,
  status: ordinal === 2 ? 'error' : 'success',
  tool_name: null,
  summary: id,
  source: { file: 'fixture.jsonl', line: ordinal, byte_offset: ordinal * 10 },
  compatibility: 'supported',
  compatibility_reason: null,
  data: {},
  extensions: {},
  raw: {},
});

describe('3D timeline view', () => {
  it('projects events without mutating the read-only input', () => {
    const events = [event('a', 1), event('b', 2, 'tool')];
    const snapshot = structuredClone(events);
    const nodes = projectCanonicalEvents(events);
    expect(nodes).toHaveLength(2);
    expect(nodes[0]?.eventId).toBe('a');
    expect(events).toEqual(snapshot);
    expect(nodes[0]?.x).not.toBe(nodes[1]?.x);
  });

  it('keeps the renderer behind a Vite async import and uses token-only CSS', () => {
    const workspace = process.cwd();
    const viewSource = readFileSync(resolve(workspace, 'apps/web/src/features/view3d/Timeline3DView.tsx'), 'utf8');
    expect(viewSource).toMatch(/import\(['"]@asv\/ui\/timeline3d['"]\)/);
    expect(viewSource).not.toMatch(/import .*Timeline3DCanvas from/);
    const css = [
      readFileSync(resolve(workspace, 'packages/ui/src/timeline3d/timeline3d.css'), 'utf8'),
      readFileSync(resolve(workspace, 'apps/web/src/features/view3d/view3d.css'), 'utf8'),
    ].join('\n');
    expect(css).not.toMatch(/#|rgb\(|hsl\(/);
  });

  it('shows a WebGL fallback and invokes the 2D callback', async () => {
    const getContext = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const onFallbackTo2D = vi.fn();
    render(<Timeline3DView events={[event('a', 1)]} onFallbackTo2D={onFallbackTo2D} />);
    await screen.findByText(/WebGL unavailable/i);
    const fallbackBanner = screen.getByRole('status');
    fireEvent.click(within(fallbackBanner).getByRole('button', { name: 'Switch back to 2D Timeline' }));
    expect(onFallbackTo2D).toHaveBeenCalledOnce();
    getContext.mockRestore();
  });
});
