import assert from 'node:assert/strict';
import { mkdtemp, mkdir, readFile, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import {
  discoverCodexSources,
  readCodexHome,
  readJsonlSource,
} from '../src/core/codex-reader.mjs';
import { normalizeRecord } from '../src/core/event-model.mjs';

async function createFixtureHome() {
  const root = await mkdtemp(path.join(os.tmpdir(), 'agent-session-viewer-'));
  const sessionDir = path.join(root, 'sessions', '2026', '12', '30');
  await mkdir(sessionDir, { recursive: true });

  await writeFile(
    path.join(root, 'session_index.jsonl'),
    [
      JSON.stringify({ id: 'session-1', thread_name: 'Fixture session', updated_at: '2026-12-30T00:00:00Z' }),
      '{"id":"broken-index"',
      JSON.stringify({ id: 'session-2', thread_name: 'Second session', updated_at: '2026-12-30T01:00:00Z' }),
      '',
    ].join('\n'),
    'utf8',
  );

  const rolloutPath = path.join(sessionDir, 'rollout-2026-12-30T00-00-00-session-1.jsonl');
  const rolloutLines = [
    JSON.stringify({
      timestamp: '2026-12-30T00:00:00.000Z',
      ordinal: 0,
      type: 'session_meta',
      payload: { session_id: 'session-1', cwd: 'C:\\fixture', cli_version: '0.180.0' },
    }),
    JSON.stringify({
      timestamp: '2026-12-30T00:00:01.000Z',
      ordinal: 1,
      type: 'event_msg',
      payload: { type: 'task_started', turn_id: 'turn-1' },
    }),
    '{this is a damaged JSON line}',
    JSON.stringify({
      timestamp: '2026-12-30T00:00:02.000Z',
      ordinal: 3,
      type: 'response_item',
      payload: { type: 'message', id: 'message-1', role: 'assistant', content: [{ type: 'text', text: 'Done' }] },
    }),
    JSON.stringify({
      timestamp: '2026-12-30T00:00:03.000Z',
      ordinal: 4,
      type: 'future_record',
      payload: { type: 'future_event', value: 42 },
    }),
    '',
  ];
  await writeFile(rolloutPath, rolloutLines.join('\n'), 'utf8');
  await writeFile(path.join(sessionDir, 'rollout-2026-12-30T00-00-01-session-2.jsonl.zst'), 'not decompressed', 'utf8');
  return { root, rolloutPath };
}

test('normalizeRecord creates a canonical event with source location', () => {
  const event = normalizeRecord(
    {
      timestamp: '2026-12-30T00:00:00.000Z',
      ordinal: 9,
      type: 'event_msg',
      payload: { type: 'token_count', info: { total_token_usage: { total_tokens: 9 } } },
    },
    { sourceFile: 'rollout.jsonl', lineNumber: 10, byteOffset: 123 },
  );

  assert.equal(event.kind, 'event_msg');
  assert.equal(event.payloadType, 'token_count');
  assert.equal(event.sessionId, null);
  assert.equal(event.ordinal, 9);
  assert.deepEqual(event.source, { file: 'rollout.jsonl', line: 10, byteOffset: 123 });
  assert.equal(event.compatibility.status, 'supported');
});

test('discoverCodexSources finds the index, JSONL rollouts, and marks Zstandard explicitly', async () => {
  const { root } = await createFixtureHome();
  const sources = await discoverCodexSources(root);

  assert.equal(sources.sessionIndex.length, 1);
  assert.equal(sources.rollouts.length, 1);
  assert.equal(sources.unsupported.length, 1);
  assert.equal(sources.unsupported[0].format, 'jsonl.zst');
  assert.equal(sources.unsupported[0].status, 'unsupported-compression');
});

test('readJsonlSource continues after a damaged line and preserves unknown records', async () => {
  const { rolloutPath } = await createFixtureHome();
  const events = [];
  for await (const event of readJsonlSource(rolloutPath)) events.push(event);

  assert.deepEqual(events.map((event) => event.kind), [
    'session_meta',
    'event_msg',
    'parse_error',
    'response_item',
    'unknown_record',
  ]);
  assert.equal(events[2].compatibility.status, 'parse-error');
  assert.equal(events[2].source.line, 3);
  assert.equal(events[3].payloadType, 'message');
  assert.equal(events[3].sessionId, 'session-1');
  assert.equal(events[4].compatibility.status, 'unknown');
  assert.equal(events[4].raw.type, 'future_record');
});

test('readCodexHome yields index entries and rollout events without changing source files', async () => {
  const { root, rolloutPath } = await createFixtureHome();
  const before = await readFile(rolloutPath, 'utf8');
  const events = [];
  for await (const event of readCodexHome(root)) events.push(event);

  assert.equal(events.filter((event) => event.kind === 'session_index_entry').length, 2);
  assert.equal(events.filter((event) => event.kind === 'session_meta').length, 1);
  assert.equal(events.filter((event) => event.kind === 'parse_error').length, 2);
  assert.ok(events.some((event) => event.kind === 'unsupported_source'));
  assert.equal(await readFile(rolloutPath, 'utf8'), before);
});
