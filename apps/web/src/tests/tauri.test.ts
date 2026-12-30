import { describe, expect, it, vi } from 'vitest';
import { createTauriSessionViewerClient } from '../services/tauri';
import type { ArchiveUpdateBatch } from '../types';
import type { TauriInvoke } from '../services/client';

describe('Tauri transport', () => {
  it('dispatches frozen command names and subscribes to archive updates', async () => {
    const invokeMock = vi.fn(async (command: string, args: unknown): Promise<unknown> => command === 'get_app_state' ? { version: 'test' } : args);
    const invoke: TauriInvoke = async <T>(command: string, args?: unknown): Promise<T> => invokeMock(command, args) as unknown as T;
    let listener: ((event: { payload: ArchiveUpdateBatch }) => void) | undefined;
    const unlisten = vi.fn();
    const client = createTauriSessionViewerClient({
      invoke,
      listen: vi.fn(async (_event, handler) => { listener = handler as typeof listener; return unlisten; }),
    });
    await expect(client.getAppState()).resolves.toEqual({ version: 'test' });
    const handler = vi.fn();
    const unsubscribe = await client.subscribeArchiveUpdates(handler);
    listener?.({ payload: { added_sessions: 1, updated_session_ids: ['s1'], new_events: 2, parse_errors: 0, indexing_in_progress: false } });
    expect(handler).toHaveBeenCalledOnce();
    unsubscribe();
    expect(unlisten).toHaveBeenCalledOnce();
    expect(invokeMock).toHaveBeenCalledWith('get_app_state', undefined);
  });

  it('supports native Tauri 2 transformCallback + plugin:event|listen when runtime.listen is absent', async () => {
    let cb: ((event: { payload: ArchiveUpdateBatch }) => void) | undefined;
    const invokeMock = vi.fn(async (command: string, _args?: unknown): Promise<unknown> => (command === 'plugin:event|listen' ? 42 : undefined));
    const invoke: TauriInvoke = async <T>(command: string, args?: unknown): Promise<T> => invokeMock(command, args) as unknown as T;
    const client = createTauriSessionViewerClient({
      invoke,
      transformCallback: <T>(callback: (event: T) => void) => {
        cb = callback as unknown as typeof cb;
        return 7;
      },
    });
    const handler = vi.fn();
    const unsubscribe = await client.subscribeArchiveUpdates(handler);
    cb?.({ payload: { added_sessions: 0, updated_session_ids: ['s2'], new_events: 1, parse_errors: 0, indexing_in_progress: true } });
    expect(handler).toHaveBeenCalledOnce();
    unsubscribe();
    expect(invokeMock).toHaveBeenCalledWith('plugin:event|unlisten', { event: 'archive://updated', eventId: 42 });
  });
});
