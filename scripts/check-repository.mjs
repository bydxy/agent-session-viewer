import { existsSync, readFileSync, statSync } from 'node:fs';
import { resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const required = [
  'README.md',
  'README.zh-CN.md',
  'LICENSE',
  'AGENTS.md',
  'CONTRIBUTING.md',
  'SECURITY.md',
  'CODE_OF_CONDUCT.md',
  'docs/ROADMAP.md',
  'docs/ARCHITECTURE.md',
  'docs/COMPATIBILITY.md',
  'assets/agent-icon.png',
  'assets/agent-hero.png',
  '.github/workflows/ci.yml',
  'src/core/codex-reader.mjs',
  'src/core/event-model.mjs',
  'src/server.mjs',
  'src/web/index.html',
  'src/web/app.js',
  'src/web/styles.css',
  'tests/reader.test.mjs',
  'tests/server.test.mjs',
  'fixtures/sanitized/sample-rollout.jsonl'
];

const missing = required.filter((file) => {
  const path = resolve(root, file);
  return !existsSync(path) || statSync(path).size === 0;
});

if (missing.length > 0) {
  console.error(`Missing required files:\n${missing.join('\n')}`);
  process.exit(1);
}

const readme = readFileSync(resolve(root, 'README.md'), 'utf8');
const readmeZh = readFileSync(resolve(root, 'README.zh-CN.md'), 'utf8');
const license = readFileSync(resolve(root, 'LICENSE'), 'utf8');
for (const marker of ['agent会话展示', 'Codex', 'MIT License']) {
  if (!readme.includes(marker)) {
    console.error(`README.md is missing marker: ${marker}`);
    process.exit(1);
  }
}
if (!license.includes('Permission is hereby granted')) {
  console.error('LICENSE is not the expected MIT license text');
  process.exit(1);
}
for (const marker of ['agent会话展示', 'Codex', 'MIT License']) {
  if (!readmeZh.includes(marker)) {
    console.error('README.zh-CN.md is missing marker: ' + marker);
    process.exit(1);
  }
}

console.log(`Repository checks passed. Verified ${required.length} required files and bilingual README markers.`);

