import { expect, test, type Page } from '@playwright/test';
import { spawn, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { appendFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

interface ServerHandle {
  url: string;
  codexHome: string;
  tempRoot: string;
  close: () => Promise<void>;
}

const repoRoot = resolve(import.meta.dirname, '../..');
const visualDir = resolve(repoRoot, 'test-results/visual');

const resolveAgentCliBinary = (): string => {
  const exeName = process.platform === 'win32' ? 'agent-cli.exe' : 'agent-cli';
  const candidates = [
    resolve(repoRoot, 'target/debug', exeName),
    resolve(repoRoot, 'target/release', exeName),
  ].filter((candidate) => existsSync(candidate));
  if (candidates.length === 0) {
    throw new Error(`agent-cli binary not found in target/. Checked: target/debug/${exeName}, target/release/${exeName}`);
  }
  candidates.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);
  return candidates[0] as string;
};

const copySanitizedSuites = (destination: string): void => {
  const suites = ['basic', 'compressed', 'edge-cases', 'redaction', 'subagents', 'metadata'];
  for (const suite of suites) {
    const source = resolve(repoRoot, 'fixtures/sanitized', suite);
    if (existsSync(source)) {
      cpSync(source, destination, { recursive: true, force: true });
    }
  }
};

const startServer = async (): Promise<ServerHandle> => {
  const tempRoot = mkdtempSync(join(tmpdir(), 'asv-e2e-'));
  const codexHome = join(tempRoot, 'codex-home');
  const indexPath = join(tempRoot, 'app-data', 'index.sqlite');
  const webDist = resolve(repoRoot, 'apps/web/dist');
  mkdirSync(codexHome, { recursive: true });
  copySanitizedSuites(codexHome);

  const cliPath = resolveAgentCliBinary();
  const child: ChildProcessWithoutNullStreams = spawn(
    cliPath,
    ['--codex-home', codexHome, '--index', indexPath, 'serve', '--port', '0', '--web-dist', webDist],
    {
      cwd: repoRoot,
      env: { ...process.env, CODEX_HOME: codexHome, HOME: tempRoot, USERPROFILE: tempRoot },
      stdio: ['pipe', 'pipe', 'pipe'],
    },
  );

  const url = await new Promise<string>((resolveUrl, rejectUrl) => {
    let stdout = '';
    let stderr = '';
    const timer = setTimeout(() => {
      rejectUrl(new Error(`agent-cli serve timed out. stdout=${stdout} stderr=${stderr}`));
    }, 15_000);
    child.stdout.on('data', (chunk: Buffer) => {
      stdout += chunk.toString('utf8');
      const line = stdout.split(/\r?\n/)[0]?.trim();
      if (line && line.startsWith('http://127.0.0.1:')) {
        clearTimeout(timer);
        resolveUrl(line);
      }
    });
    child.stderr.on('data', (chunk: Buffer) => {
      stderr += chunk.toString('utf8');
    });
    child.once('exit', (code) => {
      clearTimeout(timer);
      rejectUrl(new Error(`agent-cli serve exited early (${code}). stderr=${stderr}`));
    });
  });

  return {
    url,
    codexHome,
    tempRoot,
    close: async () => {
      child.kill();
      await new Promise<void>((done) => {
        child.once('exit', () => done());
        setTimeout(() => done(), 2000);
      });
      rmSync(tempRoot, { recursive: true, force: true });
    },
  };
};

const attachGuards = (page: Page, errors: string[]): void => {
  page.on('pageerror', (error) => errors.push(`pageerror: ${error.message}`));
  page.on('console', (message) => {
    if (message.type() === 'error') {
      errors.push(`console.error: ${message.text()}`);
    }
  });
  page.on('response', (response) => {
    if (response.url().includes('/api/') && response.status() >= 500) {
      errors.push(`API 5xx: ${response.status()} ${response.url()}`);
    }
    if (!response.url().includes('/api/') && response.status() >= 400) {
      errors.push(`Asset HTTP ${response.status()}: ${response.url()}`);
    }
  });
};

const assertNoOverflowAndCapture = async (page: Page, shotName: string): Promise<void> => {
  mkdirSync(visualDir, { recursive: true });
  const metrics = await page.evaluate(() => {
    const doc = document.documentElement;
    const viewportW = window.innerWidth;
    const toolbar = document.querySelector('.asv-app-toolbar');
    const toolbarRect = toolbar?.getBoundingClientRect();
    const clippedControls = Array.from(document.querySelectorAll('.asv-app-toolbar button, .asv-app-toolbar [role="tab"]'))
      .map((element) => {
        const rect = element.getBoundingClientRect();
        return { text: element.textContent?.trim() ?? '', left: rect.left, right: rect.right, width: rect.width, height: rect.height };
      })
      .filter((item) => item.width === 0 || item.height === 0 || item.right > viewportW + 2 || item.left < -1);
    const truncatedTabs = Array.from(document.querySelectorAll('.asv-app-toolbar [role="tab"]'))
      .filter((element) => element.scrollWidth > element.clientWidth + 2)
      .map((element) => element.textContent?.trim() ?? '');
    return {
      scrollWidth: doc.scrollWidth,
      innerWidth: viewportW,
      toolbarOverflow: toolbar ? toolbar.scrollWidth > toolbar.clientWidth + 2 : false,
      toolbarHeight: toolbarRect?.height ?? 0,
      clippedControls,
      truncatedTabs,
    };
  });
  expect(metrics.scrollWidth, `${shotName} horizontal scrollWidth`).toBeLessThanOrEqual(metrics.innerWidth + 1);
  expect(metrics.clippedControls, `${shotName} clipped toolbar controls`).toEqual([]);
  expect(metrics.truncatedTabs, `${shotName} truncated tabs`).toEqual([]);
  await page.screenshot({ path: join(visualDir, `${shotName}.png`), fullPage: false, animations: 'disabled' });
};

test.describe('Agent Session Viewer E2E & visual verification', () => {
  let server: ServerHandle | null = null;

  test.afterEach(async () => {
    if (server) {
      await server.close();
      server = null;
    }
  });

  test('renders 1280x820 Light/Dark views, subagents, and analytics cleanly', async ({ page }) => {
    server = await startServer();
    const errors: string[] = [];
    attachGuards(page, errors);

    await page.setViewportSize({ width: 1280, height: 820 });
    await page.goto(server.url, { waitUntil: 'domcontentloaded' });

    await expect(page.getByText('Agent Session Viewer')).toBeVisible();
    await expect(page.locator('.session-row').first()).toBeVisible();
    const basicSession = page.locator('.session-row', { hasText: /basic|Inspect the demo|compressed/i }).first();
    await basicSession.click();
    await expect(page.locator('.asv-timeline-row').first()).toBeVisible();

    await page.evaluate(() => { document.documentElement.dataset.theme = 'light'; });
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-light-timeline');

    await page.locator('.asv-timeline-row').first().click();
    await expect(page.getByText(/Inspector · #\d+/)).toBeVisible();

    await page.getByRole('button', { name: 'Open settings' }).click();
    const settingsDialog = page.getByRole('dialog');
    await expect(settingsDialog).toBeVisible();
    await settingsDialog.getByRole('button', { name: 'Theme' }).click();
    await page.getByRole('menuitem', { name: 'Dark' }).click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-dark-settings');
    await page.keyboard.press('Escape');
    await expect(settingsDialog).toBeHidden();

    await assertNoOverflowAndCapture(page, 'desktop-1280x820-dark-timeline');

    const parentSession = page.locator('.session-row', { hasText: 'Coordinate two independent fixture checks' }).first();
    if (await parentSession.count()) await parentSession.click();
    await page.getByRole('tab', { name: 'Agents' }).click();
    await expect(page.getByText(/1 child session/i)).toBeVisible();
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-dark-agents');

    await page.getByRole('tab', { name: 'Analytics' }).click();
    await expect(page.getByText('Model usage')).toBeVisible();
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-dark-analytics');

    await page.getByRole('tab', { name: 'Flow', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Execution flow' })).toBeVisible();

    await page.getByRole('tab', { name: 'Gallery', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Component gallery' })).toBeVisible();

    expect(errors).toEqual([]);
  });

  test('supports Ctrl+K FTS5 search, redacted export preview, and live SSE tail append', async ({ page }) => {
    server = await startServer();
    const errors: string[] = [];
    attachGuards(page, errors);

    await page.goto(server.url, { waitUntil: 'domcontentloaded' });
    await expect(page.locator('.session-row').first()).toBeVisible();
    await page.locator('.session-row', { hasText: 'Inspect the demo fixture' }).first().click();
    await expect(page.locator('.asv-timeline-row').first()).toBeVisible();

    await page.keyboard.press('Control+k');
    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await dialog.getByRole('textbox').fill('fixture');
    await expect(dialog.getByText(/fixture/i).first()).toBeVisible();
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-search');
    await page.keyboard.press('Escape');

    await page.getByRole('button', { name: 'Export session' }).click();
    const exportDialog = page.getByRole('dialog');
    await expect(exportDialog.getByText(/review the redacted preview manually/i)).toBeVisible();
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-export');
    const exportOut = join(server.tempRoot, 'e2e-export.json');
    await exportDialog.locator('#asv-export-destination').fill(exportOut);
    await exportDialog.getByRole('button', { name: 'Confirm & Export' }).click();
    await expect.poll(() => existsSync(exportOut)).toBe(true);
    const written = readFileSync(exportOut, 'utf8');
    expect(written).not.toContain('ghp_');
    expect(written).not.toContain('sk-live');

    const rolloutPath = join(server.codexHome, 'sessions', '2026', '05', '01', 'rollout-basic.jsonl');
    const liveEvent = JSON.stringify({
      id: 'e2e-live-append-1',
      timestamp: '2026-05-01T09:15:00Z',
      session_id: 'session-basic-001',
      type: 'response_item',
      payload: {
        type: 'message',
        role: 'assistant',
        content: [{ type: 'text', text: 'Live appended streaming verification event' }],
      },
    });
    appendFileSync(rolloutPath, `${liveEvent}\n`, 'utf8');

    const followButton = page.getByRole('button', { name: /Follow Tail/i });
    if ((await followButton.textContent())?.includes('Off')) {
      await followButton.click();
    }
    await expect(page.getByText(/Live appended streaming verification event/)).toBeVisible({ timeout: 10_000 });
    expect(errors).toEqual([]);
  });

  test('adapts cleanly across 760x540 compact and 720x520 minimum breakpoints in Light/Dark', async ({ page }) => {
    server = await startServer();
    const errors: string[] = [];
    attachGuards(page, errors);

    await page.setViewportSize({ width: 760, height: 540 });
    await page.goto(server.url, { waitUntil: 'domcontentloaded' });
    await expect(page.locator('.asv-timeline-row').first()).toBeVisible();
    await page.evaluate(() => { document.documentElement.dataset.theme = 'light'; });
    await assertNoOverflowAndCapture(page, 'compact-760x540-light');
    await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
    await assertNoOverflowAndCapture(page, 'compact-760x540-dark');

    await page.setViewportSize({ width: 720, height: 520 });
    await page.waitForTimeout(150);
    await page.evaluate(() => { document.documentElement.dataset.theme = 'light'; });
    await assertNoOverflowAndCapture(page, 'min-720x520-light');
    await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
    await assertNoOverflowAndCapture(page, 'min-720x520-dark');

    expect(errors).toEqual([]);
  });

  test('defaults to English, toggles to Simplified Chinese cleanly, and fits compact widths', async ({ page }) => {
    server = await startServer();
    const errors: string[] = [];
    attachGuards(page, errors);

    await page.setViewportSize({ width: 1280, height: 820 });
    await page.goto(server.url, { waitUntil: 'domcontentloaded' });
    await expect(page.locator('.asv-timeline-row').first()).toBeVisible();

    await expect.poll(() => page.evaluate(() => document.documentElement.lang)).toBe('en');
    const langToggle = page.locator('.asv-lang-toggle');
    await expect(langToggle).toHaveText('EN');
    await expect(page.getByRole('tab', { name: 'Timeline' })).toBeVisible();

    await langToggle.click();
    await expect.poll(() => page.evaluate(() => document.documentElement.lang)).toBe('zh-CN');
    await expect(langToggle).toHaveText('中文');
    await expect(page.getByRole('tab', { name: '时间线', exact: true })).toBeVisible();
    await expect(page.getByRole('tab', { name: '智能体', exact: true })).toBeVisible();
    await expect(page.getByRole('tab', { name: '统计分析', exact: true })).toBeVisible();
    await expect(page.getByRole('tab', { name: '流程', exact: true })).toBeVisible();
    await expect(page.getByRole('tab', { name: '组件', exact: true })).toBeVisible();
    await expect(page.getByText('只读', { exact: true })).toBeVisible();

    await page.getByRole('tab', { name: '流程', exact: true }).click();
    await expect(page.getByRole('heading', { name: '执行流程' })).toBeVisible();
    await page.getByRole('tab', { name: '组件', exact: true }).click();
    await expect(page.getByRole('heading', { name: '组件画廊' })).toBeVisible();
    await page.getByRole('tab', { name: '时间线', exact: true }).click();

    await page.evaluate(() => { document.documentElement.dataset.theme = 'light'; });
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-zh-cn-light');
    await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-zh-cn-dark');

    await page.setViewportSize({ width: 720, height: 520 });
    await page.waitForTimeout(150);
    await assertNoOverflowAndCapture(page, 'min-720x520-zh-cn-dark');

    await page.setViewportSize({ width: 1280, height: 820 });
    await page.getByRole('button', { name: '打开设置' }).click();
    const settingsDialog = page.getByRole('dialog');
    await expect(settingsDialog).toBeVisible();
    const languageSelect = settingsDialog.getByRole('button', { name: '语言' });
    await expect(languageSelect).toContainText('简体中文');
    await assertNoOverflowAndCapture(page, 'desktop-1280x820-zh-cn-settings');
    await languageSelect.click();
    await page.getByRole('menuitem', { name: 'English' }).click();
    await expect.poll(() => page.evaluate(() => document.documentElement.lang)).toBe('en');
    await expect(langToggle).toHaveText('EN');
    await page.keyboard.press('Escape');

    expect(errors).toEqual([]);
  });
});
