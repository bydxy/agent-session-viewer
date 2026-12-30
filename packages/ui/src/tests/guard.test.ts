import { readFileSync, readdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const walk = (directory: string): string[] => readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
  const path = join(directory, entry.name);
  return entry.isDirectory() ? walk(path) : [path];
});

describe('UI static guards', () => {
  it('keeps component styles token-driven and free of banned visual effects', () => {
    const files = walk(root).filter((path) => path.endsWith('.css') && !path.endsWith('tokens.css'));
    for (const file of files) {
      const source = readFileSync(file, 'utf8').toLowerCase();
      expect(source).not.toMatch(/gradient\s*\(/);
      expect(source).not.toMatch(/backdrop-filter\s*:\s*blur/);
      expect(source).not.toMatch(/border-left\s*:/);
      expect(source).not.toMatch(/#[0-9a-f]{3,8}\b/);
    }
  });

  it('does not render native select, unsafe HTML, or untyped escape hatches', () => {
    const files = walk(root).filter((path) => (path.endsWith('.tsx') || path.endsWith('.ts')) && !path.endsWith('.test.ts') && !path.endsWith('.test.tsx'));
    const nativeSelectPattern = new RegExp('<' + 'select\\b', 'i');
    const unsafeHtmlName = ['dangerously', 'SetInnerHTML'].join('');
    const escapeHatchName = ['@ts', '-ignore'].join('');
    const looseTypeName = ['a', 'ny'].join('');
    for (const file of files) {
      const source = readFileSync(file, 'utf8');
      expect(source).not.toMatch(nativeSelectPattern);
      expect(source).not.toContain(unsafeHtmlName);
      expect(source).not.toMatch(new RegExp('\\b' + looseTypeName + '\\b'));
      expect(source).not.toContain(escapeHatchName);
    }
  });
});
