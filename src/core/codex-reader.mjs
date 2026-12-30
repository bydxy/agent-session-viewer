import { createReadStream } from 'node:fs';
import { access, readdir } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';

import {
  createParseErrorEvent,
  createUnsupportedSourceEvent,
  normalizeIndexEntry,
  normalizeRecord,
} from './event-model.mjs';

const DEFAULT_CODEX_HOME = path.join(os.homedir(), '.codex');

function isString(value) {
  return typeof value === 'string' && value.length > 0;
}

function sourceDescriptor(filePath, format, kind, status = 'supported') {
  return {
    path: filePath,
    format,
    kind,
    status,
  };
}

async function fileExists(filePath) {
  try {
    await access(filePath);
    return true;
  } catch {
    return false;
  }
}

async function walkFiles(directory) {
  if (!(await fileExists(directory))) return [];
  const files = [];
  const entries = await readdir(directory, { withFileTypes: true });
  for (const entry of entries) {
    const entryPath = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      files.push(...await walkFiles(entryPath));
    } else if (entry.isFile()) {
      files.push(entryPath);
    }
  }
  return files;
}

/**
 * Discover the local Codex index and rollout files without opening or changing them.
 * Zstandard files are returned separately so callers can show an explicit compatibility state.
 */
export async function discoverCodexSources(codexHome = process.env.CODEX_HOME ?? DEFAULT_CODEX_HOME) {
  if (!isString(codexHome)) throw new TypeError('codexHome must be a non-empty path');
  const resolvedHome = path.resolve(codexHome);
  const indexPath = path.join(resolvedHome, 'session_index.jsonl');
  const sessionFiles = await walkFiles(path.join(resolvedHome, 'sessions'));
  const sessionIndex = (await fileExists(indexPath))
    ? [sourceDescriptor(indexPath, 'jsonl', 'session-index')]
    : [];
  const rollouts = [];
  const unsupported = [];

  for (const filePath of sessionFiles.sort((a, b) => a.localeCompare(b))) {
    const lower = filePath.toLowerCase();
    if (lower.endsWith('.jsonl.zst')) {
      unsupported.push(sourceDescriptor(filePath, 'jsonl.zst', 'rollout', 'unsupported-compression'));
    } else if (lower.endsWith('.jsonl')) {
      rollouts.push(sourceDescriptor(filePath, 'jsonl', 'rollout'));
    }
  }

  return { codexHome: resolvedHome, sessionIndex, rollouts, unsupported };
}

/**
 * Yield text lines with their UTF-8 byte offset. The final unterminated line is included.
 */
async function* readTextLines(filePath) {
  const stream = createReadStream(filePath, { encoding: 'utf8' });
  let buffer = '';
  let byteOffset = 0;
  let lineNumber = 0;

  for await (const chunk of stream) {
    buffer += chunk;
    let newlineIndex = buffer.indexOf('\n');
    while (newlineIndex !== -1) {
      const rawWithEnding = buffer.slice(0, newlineIndex + 1);
      buffer = buffer.slice(newlineIndex + 1);
      const rawLine = rawWithEnding.endsWith('\r\n')
        ? rawWithEnding.slice(0, -2)
        : rawWithEnding.slice(0, -1);
      const lineBytes = Buffer.byteLength(rawWithEnding, 'utf8');
      lineNumber += 1;
      yield { line: rawLine, lineNumber, byteOffset };
      byteOffset += lineBytes;
      newlineIndex = buffer.indexOf('\n');
    }
  }

  if (buffer.length > 0) {
    lineNumber += 1;
    yield { line: buffer, lineNumber, byteOffset };
  }
}

function getSourcePath(source) {
  return isString(source) ? source : source?.path;
}

function getSourceFormat(sourcePath, source) {
  return source?.format ?? (sourcePath?.toLowerCase().endsWith('.jsonl.zst') ? 'jsonl.zst' : 'jsonl');
}

/**
 * Read one JSONL rollout as a stream of canonical events.
 * A malformed line becomes a parse_error event and does not stop later lines.
 */
export async function* readJsonlSource(source) {
  const sourcePath = getSourcePath(source);
  if (!isString(sourcePath)) throw new TypeError('source must be a file path or source descriptor');
  const format = getSourceFormat(sourcePath, source);
  if (format === 'jsonl.zst' || sourcePath.toLowerCase().endsWith('.jsonl.zst')) {
    yield createUnsupportedSourceEvent({
      sourceFile: sourcePath,
      format: 'jsonl.zst',
    });
    return;
  }

  let sessionId = null;
  for await (const line of readTextLines(sourcePath)) {
    if (line.line.trim().length === 0) continue;
    const location = {
      sourceFile: sourcePath,
      lineNumber: line.lineNumber,
      byteOffset: line.byteOffset,
    };
    try {
      const record = JSON.parse(line.line);
      const event = normalizeRecord(record, location);
      if (event.sessionId) sessionId = event.sessionId;
      else if (sessionId) event.sessionId = sessionId;
      yield event;
    } catch (error) {
      yield createParseErrorEvent(error instanceof Error ? error.message : String(error), line.line, location);
    }
  }
}

/** Alias that makes the rollout-specific intent explicit for callers. */
export const readCodexRollout = readJsonlSource;

export async function* readSessionIndex(source) {
  const sourcePath = getSourcePath(source);
  if (!isString(sourcePath)) throw new TypeError('source must be a file path or source descriptor');
  for await (const line of readTextLines(sourcePath)) {
    if (line.line.trim().length === 0) continue;
    const location = {
      sourceFile: sourcePath,
      lineNumber: line.lineNumber,
      byteOffset: line.byteOffset,
    };
    try {
      yield normalizeIndexEntry(JSON.parse(line.line), location);
    } catch (error) {
      yield createParseErrorEvent(error instanceof Error ? error.message : String(error), line.line, location);
    }
  }
}

/**
 * Stream all discovered index entries, rollout events, and explicit unsupported sources.
 */
export async function* readCodexHome(codexHome = process.env.CODEX_HOME ?? DEFAULT_CODEX_HOME) {
  const sources = await discoverCodexSources(codexHome);
  for (const index of sources.sessionIndex) {
    yield* readSessionIndex(index);
  }
  for (const source of sources.unsupported) {
    yield createUnsupportedSourceEvent({
      sourceFile: source.path,
      format: source.format,
    });
  }
  for (const rollout of sources.rollouts) {
    yield* readJsonlSource(rollout);
  }
}

/** Collect the stream for consumers that prefer a single result object. */
export async function scanCodexHome(codexHome = process.env.CODEX_HOME ?? DEFAULT_CODEX_HOME) {
  const sources = await discoverCodexSources(codexHome);
  const events = [];
  for await (const event of readCodexHome(codexHome)) events.push(event);
  return { sources, events };
}

export { DEFAULT_CODEX_HOME };
