import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

test('server exposes a fast indexed list and a normalized session detail', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'agent-session-viewer-server-'));
  const sessionDir = path.join(root, 'sessions', '2026', '12', '30');
  await mkdir(sessionDir, { recursive: true });
  const fixture = await readFile(path.join(process.cwd(), 'fixtures', 'sanitized', 'sample-rollout.jsonl'), 'utf8');
  await writeFile(path.join(root, 'session_index.jsonl'), JSON.stringify({
    id: 'fixture-session-001',
    thread_name: 'Smoke session',
    updated_at: '2026-12-30T00:00:00Z',
    cwd: 'C:\\Users\\private\\workspace',
  }), 'utf8');
  await writeFile(path.join(sessionDir, 'rollout-smoke.jsonl'), fixture, 'utf8');

  const previousCodexHome = process.env.CODEX_HOME;
  const previousPort = process.env.AGENT_SESSION_PORT;
  process.env.CODEX_HOME = root;
  process.env.AGENT_SESSION_PORT = '0';
  const { createAppServer } = await import(`../src/server.mjs?server-test=${Date.now()}`);
  const server = createAppServer();
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const address = server.address();
  const base = `http://127.0.0.1:${address.port}`;
  try {
    const health = await (await fetch(`${base}/api/health`)).json();
    assert.equal(health.ok, true);
    assert.equal(health.sessionCount, 1);

    const list = await (await fetch(`${base}/api/sessions`)).json();
    assert.equal(list.sessions[0].id, 'fixture-session-001');
    assert.equal(list.sessions[0].cwd.includes('private'), false);

    let detail = await (await fetch(`${base}/api/sessions/fixture-session-001`)).json();
    for (let attempt = 0; attempt < 10 && detail.events.length === 0; attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, 20));
      detail = await (await fetch(`${base}/api/sessions/fixture-session-001`)).json();
    }
    assert.equal(detail.events.length, 5);
    assert.equal(detail.path.includes('C:'), false);
    assert.equal(detail.events[0].source.file, undefined);
    assert.equal(detail.events[0].raw.payload.cwd, '…/<WORKSPACE>');

    const badRequest = await fetch(`${base}/api/%E0%A4%A`);
    assert.equal(badRequest.status, 400);
  } finally {
    await new Promise((resolve, reject) => server.close((error) => (error ? reject(error) : resolve())));
    if (previousCodexHome === undefined) delete process.env.CODEX_HOME;
    else process.env.CODEX_HOME = previousCodexHome;
    if (previousPort === undefined) delete process.env.AGENT_SESSION_PORT;
    else process.env.AGENT_SESSION_PORT = previousPort;
  }
});
