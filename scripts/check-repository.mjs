import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, extname, join, relative, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const required = [
  'README.md',
  'README.zh-CN.md',
  'LICENSE',
  'AGENTS.md',
  'GEMINI.md',
  'CONTRIBUTING.md',
  'SECURITY.md',
  'CODE_OF_CONDUCT.md',
  'docs/ROADMAP.md',
  'docs/ARCHITECTURE.md',
  'docs/COMPATIBILITY.md',
  'docs/CODE_STANDARDS.md',
  'docs/DESIGN_SYSTEM.md',
  'docs/DESIGN_TOKENS.md',
  'docs/UI_COMPONENTS.md',
  'docs/UX_GUIDELINES.md',
  'docs/PERFORMANCE.md',
  'docs/SECURITY.md',
  'docs/TESTING.md',
  'docs/AGENT_WORKFLOW.md',
  'docs/DEVELOPMENT.md',
  'docs/DECISIONS.md',
  'docs/TASKS.md',
  'docs/PROGRESS.md',
  'docs/BUGS.md',
  'docs/AGENT_STATUS.md',
  'docs/CHANGELOG.md',
  'docs/NEXT.md',
  'docs/RELEASE_CHECKLIST.md',
  'docs/FEATURE_MATRIX.md',
  'docs/INNOVATION_MATRIX.md',
  'docs/COMPONENT_MATRIX.md',
  'docs/COMPONENT_LIBRARY.md',
  'docs/MOTION_SYSTEM.md',
  'docs/DATA_DIAGNOSTICS.md',
  'assets/agent-icon.png',
  'assets/agent-hero.png',
  '.github/workflows/ci.yml'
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

const markdownFiles = [
  ...readdirSync(root)
    .filter((name) => name.endsWith('.md'))
    .map((name) => resolve(root, name)),
  ...readdirSync(resolve(root, 'docs'))
    .filter((name) => name.endsWith('.md'))
    .map((name) => resolve(root, 'docs', name))
];

const brokenLinks = [];
const linkPattern = /\[[^\]]+\]\(([^)]+)\)/g;
for (const filePath of markdownFiles) {
  const content = readFileSync(filePath, 'utf8');
  for (const match of content.matchAll(linkPattern)) {
    const rawTarget = match[1].trim();
    if (
      !rawTarget ||
      rawTarget.startsWith('http://') ||
      rawTarget.startsWith('https://') ||
      rawTarget.startsWith('#') ||
      rawTarget.startsWith('mailto:')
    ) {
      continue;
    }
    const cleanTarget = rawTarget.split('#')[0].split('?')[0];
    if (!cleanTarget) {
      continue;
    }
    const resolvedTarget = resolve(dirname(filePath), cleanTarget);
    if (!existsSync(resolvedTarget)) {
      brokenLinks.push(`${relative(root, filePath)} -> ${rawTarget}`);
    }
  }
}

if (brokenLinks.length > 0) {
  console.error(`Broken relative markdown links:\n${brokenLinks.join('\n')}`);
  process.exit(1);
}

const SKIP_DIRS = new Set(['.git', '.openidea', '.worktrees', 'node_modules', 'target', 'dist', 'build', '.playwright-mcp']);
const TEXT_EXTS = new Set(['.md', '.mjs', '.js', '.ts', '.tsx', '.rs', '.json', '.toml', '.yml', '.yaml', '.css', '.html', '.txt', '.jsonl']);

function collectTextFiles(dir, out = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(entry.name)) {
      continue;
    }
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      collectTextFiles(full, out);
    } else if (entry.isFile() && (TEXT_EXTS.has(extname(entry.name)) || entry.name === 'LICENSE')) {
      out.push(full);
    }
  }
  return out;
}

const secretFindings = [];
const removedThreeDFindings = [];
const selfRel = 'scripts/check-repository.mjs';
const rules = [
  { name: 'conflict-marker', regex: /^(?:<{7}|>{7})\s/m },
  { name: 'private-key-header', regex: /-----BEGIN (?:RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----/ },
  { name: 'github-pat', regex: /ghp_[A-Za-z0-9]{12,}/ },
  { name: 'aws-access-key', regex: /AKIA[0-9A-Z]{16}/ },
  { name: 'api-key-literal', regex: /\bsk-(?!test-redacted)[A-Za-z0-9_-]{16,}/ },
  { name: 'windows-home-path', regex: /[A-Za-z]:\\Users\\(?!<)/ },
  { name: 'posix-home-path', regex: /(?:^|[\s`'"])\/(?:Users|home)\/(?!<|\.\.\.)[A-Za-z0-9._-]{2,}/ }
];
const removedThreeDPattern = /\b3D\b|webgl|timeline3d|view3d/i;

const scannedFiles = collectTextFiles(root);
for (const filePath of scannedFiles) {
  const rel = relative(root, filePath).replaceAll('\\', '/');
  if (rel === selfRel) {
    continue;
  }
  const content = readFileSync(filePath, 'utf8');
  for (const rule of rules) {
    if (rule.regex.test(content)) {
      secretFindings.push(`${rel}: matched ${rule.name}`);
    }
  }
  if (removedThreeDPattern.test(content)) {
    removedThreeDFindings.push(`${rel}: removed 3D implementation reference`);
  }
}

if (secretFindings.length > 0) {
  console.error(`Repository hygiene / security scan failed:\n${secretFindings.join('\n')}`);
  process.exit(1);
}

if (removedThreeDFindings.length > 0) {
  console.error(`二维化守卫失败，发现已移除的 3D 实现引用:\n${removedThreeDFindings.join('\n')}`);
  process.exit(1);
}

console.log(
  `Repository checks passed. Verified ${required.length} required files, bilingual README markers, ${markdownFiles.length} markdown documents, and ${scannedFiles.length} scanned text files.`
);
