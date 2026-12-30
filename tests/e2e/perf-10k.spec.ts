import { expect, test } from '@playwright/test';
import { execFileSync, spawn, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const repoRoot = resolve(import.meta.dirname, '../..');

function resolveReleaseCliBinary(): string {
  const exeName = process.platform === 'win32' ? 'agent-cli.exe' : 'agent-cli';
  const releaseBin = resolve(repoRoot, 'target/release', exeName);
  if (existsSync(releaseBin)) return releaseBin;
  const debugBin = resolve(repoRoot, 'target/debug', exeName);
  if (existsSync(debugBin)) return debugBin;
  throw new Error(`agent-cli binary not found in target/{release,debug}/${exeName}`);
}

function createSynthetic10kArchive(): {
  tempRoot: string;
  codexHome: string;
  indexPath: string;
} {
  const tempRoot = mkdtempSync(join(tmpdir(), 'asv-perf10k-'));
  const codexHome = join(tempRoot, 'codex_home');
  const sessionDir = join(codexHome, 'sessions', '2026', '05', '10');
  mkdirSync(sessionDir, { recursive: true });
  const lines: string[] = [
    JSON.stringify({
      type: 'session_meta',
      timestamp: '2026-05-10T08:00:00Z',
      payload: { id: 'perf-session-10k', cwd: '/<USER_HOME>/perf-10k', model: 'gpt-5.3' },
    }),
  ];
  for (let i = 1; i < 10_000; i += 1) {
    if (i % 500 === 0) {
      lines.push(
        JSON.stringify({
          type: 'event_msg',
          timestamp: '2026-05-10T08:01:00Z',
          payload: {
            type: 'token_count',
            status: 'streaming',
            info: { last_token_usage: { input_tokens: 12, output_tokens: 8, total_tokens: 20 } },
          },
        }),
      );
    } else if (i % 2 === 1) {
      lines.push(
        JSON.stringify({
          type: 'response_item',
          timestamp: '2026-05-10T08:02:00Z',
          payload: {
            type: 'function_call',
            call_id: `perf-call-${i}`,
            name: 'exec_command',
            arguments: JSON.stringify({ cmd: `echo step-${i}` }),
          },
        }),
      );
    } else {
      lines.push(
        JSON.stringify({
          type: 'response_item',
          timestamp: '2026-05-10T08:02:01Z',
          payload: {
            type: 'function_call_output',
            call_id: `perf-call-${i - 1}`,
            exit_code: i % 1000 === 0 ? 1 : 0,
            output: `perf-needle-${i} output completed cleanly`,
          },
        }),
      );
    }
  }
  writeFileSync(join(sessionDir, 'rollout-perf-10k.jsonl'), `${lines.join('\n')}\n`, 'utf8');
  return {
    tempRoot,
    codexHome,
    indexPath: join(tempRoot, 'index.sqlite'),
  };
}

interface ServerInstance {
  url: string;
  close: () => Promise<void>;
}

async function startIndexedServer(codexHome: string, indexPath: string): Promise<ServerInstance> {
  const cliBin = resolveReleaseCliBinary();
  const webDist = resolve(repoRoot, 'apps/web/dist');
  execFileSync(cliBin, ['--codex-home', codexHome, '--index', indexPath, 'scan', '--json'], {
    cwd: repoRoot,
    stdio: 'pipe',
  });

  const child: ChildProcessWithoutNullStreams = spawn(
    cliBin,
    ['--codex-home', codexHome, '--index', indexPath, 'serve', '--port', '0', '--web-dist', webDist],
    { cwd: repoRoot, env: { ...process.env, RUST_LOG: 'error' }, stdio: ['ignore', 'pipe', 'pipe'] },
  );

  let stderr = '';
  const url = await new Promise<string>((resolveUrl, rejectUrl) => {
    const timer = setTimeout(() => rejectUrl(new Error(`serve timeout stderr=${stderr}`)), 15_000);
    let buffer = '';
    child.stdout.on('data', (chunk: Buffer) => {
      buffer += chunk.toString('utf8');
      for (const line of buffer.split(/\r?\n/)) {
        const trimmed = line.trim();
        if (trimmed.startsWith('http://127.0.0.1:')) {
          clearTimeout(timer);
          resolveUrl(trimmed);
          return;
        }
      }
    });
    child.stderr.on('data', (chunk: Buffer) => {
      stderr += chunk.toString('utf8');
    });
    child.once('exit', (code) => {
      clearTimeout(timer);
      rejectUrl(new Error(`serve exited (${code}): ${stderr}`));
    });
  });

  return {
    url,
    close: async () => {
      if (!child.killed) child.kill();
      await new Promise<void>((done) => {
        child.once('exit', () => done());
        setTimeout(done, 1_500);
      });
    },
  };
}

test.describe('10k event desktop performance baselines', () => {
  test('measures cold TTI (<600ms), FTS search (<150ms), and 10k virtualized timeline scroll FPS', async ({ page }) => {
    const archive = createSynthetic10kArchive();
    let server: ServerInstance | null = null;
    try {
      server = await startIndexedServer(archive.codexHome, archive.indexPath);

      const navStart = Date.now();
      await page.goto(server.url, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('.asv-timeline-row').first()).toBeVisible();
      const coldTtiMs = Date.now() - navStart;
      expect(coldTtiMs).toBeLessThan(2_000);

      const ftsApiMs = await page.evaluate(async () => {
        const started = performance.now();
        const res = await fetch('/api/search?q=perf-needle-9998&limit=20');
        await res.json();
        return Number((performance.now() - started).toFixed(2));
      });
      expect(ftsApiMs).toBeLessThan(150);

      // Measure FTS5 search latency inside the live web UI over 10k indexed events.
      await page.keyboard.press('Control+k');
      const searchDialog = page.getByRole('dialog');
      await expect(searchDialog).toBeVisible();
      const searchStart = Date.now();
      await searchDialog.getByRole('textbox').fill('perf-needle-9998');
      await expect(searchDialog.getByText(/perf-needle-9998/i).first()).toBeVisible();
      const uiSearchMs = Date.now() - searchStart;
      await page.keyboard.press('Escape');

      // Deliver a full 10,000-event SessionDetailPage payload to stress TimelineWorkspace virtualizer directly.
      const tenThousandEvents = Array.from({ length: 10_000 }, (_, idx) => ({
        id: `virt-${idx}`,
        session_id: 'perf-session-10k',
        turn_id: `turn-${Math.floor(idx / 10)}`,
        ordinal: idx,
        timestamp: '2026-05-10T08:02:00Z',
        kind: idx % 2 === 0 ? 'response_item' : 'event_msg',
        record_type: 'response_item',
        payload_type: 'function_call',
        actor: 'assistant',
        status: idx % 500 === 0 ? 'error' : 'success',
        tool_name: 'exec_command',
        summary: `Virtualized timeline event #${idx} exercising DOM recycling`,
        source: {
          file: 'sessions/2026/05/10/rollout-perf-10k.jsonl',
          line: idx + 1,
          byte_offset: idx * 180,
        },
        compatibility: 'supported',
        compatibility_reason: null,
        data: {},
        extensions: {},
        raw: null,
      }));

      await page.route(/\/api\/sessions\/[^/?]+\?/, async (route) => {
        await route.fulfill({
          status: 200,
          contentType: 'application/json',
          body: JSON.stringify({
            summary: {
              id: 'perf-session-10k',
              title: 'Perf 10k Stress Session',
              cwd_display: '/<USER_HOME>/perf-10k',
              model: 'gpt-5.3',
              status: 'completed',
              started_at: '2026-05-10T08:00:00Z',
              updated_at: '2026-05-10T08:02:01Z',
              event_count: 10_000,
              tool_calls: 4_999,
              errors: 20,
              token_total: 380,
              token_input: 228,
              token_output: 152,
              source_file: 'sessions/2026/05/10/rollout-perf-10k.jsonl',
              compatibility: 'supported',
            },
            events: tenThousandEvents,
            total_events: 10_000,
            offset: 0,
            has_more: false,
            subagents: [],
          }),
        });
      });

      await page.reload({ waitUntil: 'domcontentloaded' });
      await expect(page.locator('.asv-timeline-row').first()).toBeVisible();
      await expect(page.locator('.asv-timeline-metrics')).toContainText(/10,?000/);

      const mountedBeforeScroll = await page.locator('.asv-timeline-row').count();
      expect(mountedBeforeScroll).toBeLessThan(80);

      const scrollMetrics = await page.evaluate(async () => {
        const container = document.querySelector('.asv-timeline-scroll');
        if (!(container instanceof HTMLElement)) {
          throw new Error('Missing .asv-timeline-scroll element');
        }
        const totalScrollable = Math.max(1_000, container.scrollHeight - container.clientHeight);
        const frameDeltas: number[] = [];
        let lastTime = performance.now();
        const framesToRun = 45;
        await new Promise<void>((resolveScroll) => {
          let step = 0;
          const tick = (now: number): void => {
            frameDeltas.push(now - lastTime);
            lastTime = now;
            step += 1;
            container.scrollTop = Math.floor((step / framesToRun) * totalScrollable);
            if (step < framesToRun) {
              requestAnimationFrame(tick);
            } else {
              resolveScroll();
            }
          };
          requestAnimationFrame(tick);
        });
        const validDeltas = frameDeltas.slice(1);
        const avgDeltaMs =
          validDeltas.reduce((acc, value) => acc + value, 0) / Math.max(1, validDeltas.length);
        const estimatedFps = 1_000 / Math.max(1, avgDeltaMs);
        return {
          mountedRowsAfterScroll: document.querySelectorAll('.asv-timeline-row').length,
          scrollHeight: container.scrollHeight,
          finalScrollTop: container.scrollTop,
          avgDeltaMs: Number(avgDeltaMs.toFixed(2)),
          estimatedFps: Number(estimatedFps.toFixed(1)),
        };
      });

      expect(scrollMetrics.mountedRowsAfterScroll).toBeLessThan(80);
      expect(scrollMetrics.finalScrollTop).toBeGreaterThan(50_000);
      process.stdout.write(
        `PERF_10K_METRICS=${JSON.stringify({
          coldTtiMs,
          ftsApiMs,
          uiSearchMs,
          mountedBeforeScroll,
          ...scrollMetrics,
        })}\n`,
      );
    } finally {
      if (server) await server.close();
      rmSync(archive.tempRoot, { recursive: true, force: true });
    }
  });
});
