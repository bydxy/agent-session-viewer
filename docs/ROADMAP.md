# Roadmap

Features move from **Planned** to **Supported** only when code, automated tests against sanitized fixtures, and a target-platform verification pass exist together.

## Milestones

### Phase 0 — Repository Baseline *(Done)*
- [x] Bilingual documentation, architecture spec, and compatibility rules
- [x] MIT license, security policy, and contributor guidelines
- [x] Automated repository structure check (`npm run check`)

### Phase 1 — `agent-core`: Reader & Canonical Event Model
- [ ] Rust workspace setup + sanitized Codex fixture suite
- [ ] `CODEX_HOME` auto-discovery (`CODEX_HOME` override and `~/.codex` fallback)
- [ ] Streaming reader for `.jsonl` and `.jsonl.zst` (Zstandard)
- [ ] Tolerance for empty files, half-written lines, malformed JSON (`parse_error`), and log rotation
- [ ] Canonical event model preserving `source { file, line, byte_offset }`, `parser_version`, and `compatibility` status
- [ ] Preservation and degraded display for unknown record/payload types

### Phase 2 — Rebuildable SQLite & FTS5 Index
- [ ] Local SQLite schema for sessions, turns, events, tool calls, errors, and token usage
- [ ] FTS5 full-text search across sessions and event summaries
- [ ] Incremental scan tracking via file identity, `mtime`, `byte_offset`, and `parser_version`
- [ ] One-command full index drop & rebuild from source rollouts
- [ ] Optional read-only metadata enrichment from `session_index.jsonl` and Codex SQLite files

### Phase 3 — Real-Time Observation
- [ ] Filesystem watcher with debounce and partial-line buffering
- [ ] Byte-offset incremental tailing without re-parsing whole files
- [ ] Core event bus pushing live updates to Tauri IPC and Web SSE/WebSocket
- [ ] Pause / Follow-tail / Jump-to-latest controls in the UI without scroll jitter

### Phase 4 — Minimalist 2D UI & Visualization
- [ ] Tauri 2 desktop shell + shared React / TypeScript UI
- [ ] Three-pane layout: session archive rail, chronological 2D timeline, metadata & raw inspector
- [ ] Virtualized event list (`TanStack Virtual`) for 10k+ event sessions
- [ ] Subtle Motion/SVG state transitions with `prefers-reduced-motion` support
- [ ] Agent branch tree and tool-call execution graph
- [ ] Explicit JSON / Markdown export with redaction preview
- [ ] Optional 3D spatial view built strictly on canonical events

### Phase 5 — CLI, Packaging & Compatibility Matrix
- [ ] `agent` CLI (`scan`, `search`, `export`, `doctor`, `rebuild-index`)
- [ ] Reproducible installers / portable builds (Windows, macOS, Linux — each marked supported only after native smoke testing)
- [ ] Versioned parser regression matrix in GitHub Actions against sanitized Codex fixtures

## Release Policy

- **v0.1.0**: `agent-core` reader, canonical event model, SQLite/FTS5 index, and 2D timeline skeleton.
- **v0.2.0**: Real-time file watcher, tool-call trace, error jump, and agent session tree.
- **v0.3.0**: Export with redaction preview, 2D timeline transitions, optional 3D view, and cross-session search.
- **v0.4.0+**: Signed multi-platform desktop artifacts, `agent` CLI, and decoupled parser compatibility updates.
