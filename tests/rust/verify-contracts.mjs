import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { extname, join, relative, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '../..');

const collectCss = (dir, out = []) => {
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) collectCss(full, out);
    else if (entry.isFile() && extname(entry.name) === '.css') out.push(full);
  }
  return out;
};

const cssFiles = [
  ...collectCss(resolve(root, 'packages/ui/src')),
  ...collectCss(resolve(root, 'apps/web/src')),
];

const violations = [];
for (const file of cssFiles) {
  const rel = relative(root, file).replaceAll('\\', '/');
  if (rel === 'packages/ui/src/tokens/tokens.css') continue;
  const text = readFileSync(file, 'utf8');
  if (/#[0-9a-f]{3,8}/i.test(text) || /rgba?\(|hsla?\(/i.test(text)) {
    violations.push(`${rel}: contains hardcoded color literal`);
  }
  if (/linear-gradient|radial-gradient/i.test(text)) {
    violations.push(`${rel}: contains forbidden gradient`);
  }
  if (/backdrop-filter\s*:/i.test(text)) {
    violations.push(`${rel}: contains forbidden backdrop-filter`);
  }
  if (/border-left\s*:/i.test(text)) {
    violations.push(`${rel}: contains forbidden border-left stripe`);
  }
}

const tsFiles = [];
const collectTs = (dir) => {
  if (!existsSync(dir)) return;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) collectTs(full);
    else if (entry.isFile() && /\.(tsx?)$/.test(entry.name) && !entry.name.includes('.test.')) {
      tsFiles.push(full);
    }
  }
};
collectTs(resolve(root, 'packages/ui/src'));
collectTs(resolve(root, 'apps/web/src'));

for (const file of tsFiles) {
  const rel = relative(root, file).replaceAll('\\', '/');
  const text = readFileSync(file, 'utf8');
  if (/<select[\s>]/.test(text)) {
    violations.push(`${rel}: contains forbidden native <select>`);
  }
  if (/dangerouslySetInnerHTML/.test(text)) {
    violations.push(`${rel}: contains forbidden dangerouslySetInnerHTML`);
  }
}

const tauriTs = readFileSync(resolve(root, 'apps/web/src/services/tauri.ts'), 'utf8');
const appTsx = readFileSync(resolve(root, 'apps/web/src/App.tsx'), 'utf8');
const desktopLib = readFileSync(resolve(root, 'apps/desktop/src-tauri/src/lib.rs'), 'utf8');
const desktopBackend = readFileSync(resolve(root, 'apps/desktop/src-tauri/src/backend.rs'), 'utf8');
const httpTs = readFileSync(resolve(root, 'apps/web/src/services/http.ts'), 'utf8');
const cliLib = readFileSync(resolve(root, 'crates/agent-cli/src/lib.rs'), 'utf8');

const ipcCommands = [
  'get_app_state',
  'list_sessions',
  'get_session_detail',
  'get_event_raw',
  'search_sessions',
  'select_codex_home',
  'rebuild_index',
  'preview_export',
  'export_session',
  'get_stats_overview',
  'open_safe_url',
  'open_codex_home',
  'set_ui_scale',
];

for (const cmd of ipcCommands) {
  if (!tauriTs.includes(`'${cmd}'`) && !appTsx.includes(`'${cmd}'`)) {
    violations.push(`frontend missing IPC command ${cmd}`);
  }
  if (!desktopLib.includes(cmd) || !desktopBackend.includes(cmd)) {
    violations.push(`desktop backend missing IPC command ${cmd}`);
  }
}

for (const route of [
  '/api/state',
  '/api/sessions',
  '/api/search',
  '/api/stats',
  '/api/index/rebuild',
  '/api/export/preview',
  '/api/export',
  '/api/open-url',
  '/api/codex-home/select',
  '/api/codex-home/open',
  '/api/events',
]) {
  if (!httpTs.includes(route) || !cliLib.includes(route)) {
    violations.push(`HTTP contract drift on route ${route}`);
  }
}

if (violations.length > 0) {
  console.error(`Contract & UI guard failed:\n${violations.join('\n')}`);
  process.exit(1);
}

console.log(
  `Contracts & UI guards passed (${cssFiles.length} CSS files, ${tsFiles.length} TS/TSX modules, ${ipcCommands.length} IPC commands).`,
);
