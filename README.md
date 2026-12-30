<div align="center">
  <img src="./assets/agent-icon.png" alt="Agent Session Viewer" width="88" />
  <h1>Agent Session Viewer</h1>
  <p><strong>agent会话展示</strong> — Local-first observability for Codex sessions.</p>
  <p>
    <a href="./README.zh-CN.md">简体中文</a> ·
    <a href="./docs/ARCHITECTURE.md">Architecture</a> ·
    <a href="./docs/ROADMAP.md">Roadmap</a> ·
    <a href="./docs/COMPATIBILITY.md">Compatibility</a> ·
    <a href="./CONTRIBUTING.md">Contributing</a>
  </p>
  <p>
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square&color=1f2937" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/scope-Codex-0f766e?style=flat-square" alt="Codex" />
    <img src="https://img.shields.io/badge/stage-design_%26_spec-334155?style=flat-square" alt="Design & Spec" />
  </p>
</div>

<p align="center">
  <img src="./assets/agent-hero.png" alt="Agent Session Viewer 2D timeline concept" width="880" />
</p>
<p align="center"><sub>Design preview of the three-pane 2D timeline and event inspector.</sub></p>

---

**Agent Session Viewer** (**agent会话展示**) turns persisted Codex logs on your machine into a searchable, chronological engineering record. It is built for developers inspecting long agent runs — prompts, tool calls, command output, retries, and token counts — without touching source files.

> [!NOTE]
> This repository is currently at the **architecture and specification baseline** (`npm run check`). Implementation milestones are tracked in [docs/ROADMAP.md](./docs/ROADMAP.md). Independent community project — not affiliated with OpenAI.

## Design Goals

- **Fast at scale** — Target architecture pairs a streaming Rust core (`agent-core`), byte-offset incremental reads, and a rebuildable SQLite + FTS5 index inside a Tauri 2 shell.
- **2D-first timeline** — High-contrast **2D timeline** as the default view, with virtualized scrolling for 10k+ event sessions and collapsible raw JSON inspection. An optional 3D graph layer consumes the same canonical events and falls back to 2D when WebGL is unavailable.
- **Strictly read-only** — Never modifies, truncates, or deletes Codex files, and never re-executes logged commands. Exports require explicit user action and pass through redaction first.
- **Resilient to format drift** — Malformed JSONL lines emit recoverable `parse_error` events. Unrecognized Codex record types and payload fields are preserved intact and rendered in degraded mode.

## Target Architecture

Desktop, CLI, and local Web are designed to share one canonical event model produced by the Rust core:

```mermaid
flowchart LR
    A["Codex Home<br/>rollout.jsonl / .zst / session_index"] --> B["agent-core (Rust)<br/>Stream · Parse · Watch · Index"]
    B --> C["Canonical Event Model<br/>file · line · byte_offset"]
    C --> D["agent-desktop (Tauri 2)"]
    C --> E["agent-web (Local HTTP / SSE)"]
    C --> F["agent-cli"]
```

| Component | Stack | Role |
| --- | --- | --- |
| `agent-core` | Rust, SQLite (FTS5), Zstd | Streaming reader, versioned Codex parser, byte-offset resume, file watcher, redaction. |
| `agent-desktop` | Tauri 2, React, TypeScript | Native desktop window, IPC event stream, local updates. |
| `agent-web` | React, TypeScript, TanStack Virtual | Shared 2D timeline, agent tree, tool trace, optional 3D view. |
| `agent-cli` | Rust | Terminal scan, query, diagnostics, and redacted export. |

See [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) for process boundaries, SQLite rebuild guarantees, and the real-time pipeline.

## Data & Privacy Boundary

- **Scope**: First release targets persisted, locally visible **Codex** sessions only (`CODEX_HOME` / `~/.codex`).
- **Source of truth**: Rollout files (`sessions/**/*.jsonl`, `.jsonl.zst`) are the sole source of truth. Local SQLite indexes can be deleted and rebuilt at any time.
- **Untrusted content**: Event payloads and command outputs are rendered strictly as text.
- **Redaction**: Account IDs, absolute paths, Git remotes, tokens, keys, and sensitive parameters are redacted before export. Always review exported artifacts manually before sharing.

Read [docs/COMPATIBILITY.md](./docs/COMPATIBILITY.md) and [SECURITY.md](./SECURITY.md) for details.

## Repository Check

Requires Node.js 20+ and Git:

```bash
git clone https://github.com/bydxy/agent-session-viewer.git
cd agent-session-viewer
npm run check
```

## Contributing & License

Contributions of parser observations, sanitized fixtures, and code are welcome. Please read [CONTRIBUTING.md](./CONTRIBUTING.md) and [AGENTS.md](./AGENTS.md) before opening a pull request — **never commit real Codex sessions, credentials, or local paths**.

Released under the [MIT License](./LICENSE).
