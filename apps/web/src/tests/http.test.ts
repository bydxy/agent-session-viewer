import { describe, expect, it, vi } from 'vitest';
import { createHttpSessionViewerClient } from '../services/http';

describe('HTTP transport', () => {
  it('returns a structured error when the local backend is offline', async () => {
    const fetchImpl = vi.fn(async () => { throw new TypeError('offline'); }) as unknown as typeof fetch;
    const client = createHttpSessionViewerClient({ baseUrl: 'http://127.0.0.1:1', fetchImpl });
    await expect(client.listSessions()).rejects.toMatchObject({ code: 'transport_unavailable' });
  });

  it('returns a structured error on HTTP 500 instead of an empty result', async () => {
    const response = new Response(JSON.stringify({ message: 'index failed' }), { status: 500, statusText: 'Server Error' });
    const fetchImpl = vi.fn(async () => response) as unknown as typeof fetch;
    const client = createHttpSessionViewerClient({ baseUrl: 'http://127.0.0.1', fetchImpl });
    await expect(client.listSessions()).rejects.toMatchObject({ code: 'http_error', details: { status: 500 } });
  });
});


