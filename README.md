<div align="center">
  <img src="./assets/agent-icon.png" alt="agent会话展示 icon" width="144" />
  <h1>Agent Session Viewer</h1>
  <p><strong>agent会话展示</strong></p>
  <p>A local-first Codex session viewer for tool calls, errors, file changes, and token usage.</p>
  <p><a href="./README.zh-CN.md">简体中文</a> · <a href="./docs/ROADMAP.md">Roadmap</a> · <a href="./CONTRIBUTING.md">Contributing</a></p>
  <p>
    <a href="https://github.com/bydxy/agent-session-viewer/stargazers"><img src="https://img.shields.io/github/stars/bydxy/agent-session-viewer?style=flat-square&logo=github" alt="GitHub stars" /></a>
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/status-foundation-orange?style=flat-square" alt="Foundation stage" />
    <img src="https://img.shields.io/badge/scope-Codex--only-6e56cf?style=flat-square" alt="Codex only" />
  </p>
</div>

<p align="center">
  <img src="./assets/agent-hero.png" alt="Codex session observability dashboard concept preview" width="960" />
</p>
<p align="center"><sub>Concept preview. A real product screenshot will replace this artwork when the first viewer build is available.</sub></p>

> **Early foundation release**
> Agent Session Viewer reads Codex session records already persisted on your machine and is being built into a searchable, explainable, visual engineering record. This repository currently contains product foundations, architecture documents, visual assets, and structure checks. The reader, indexer, real-time watcher, and desktop UI are under development.

## What is Agent Session Viewer?

Agent Session Viewer is a **Codex session viewer**, **Codex session log explorer**, and planned **AI coding agent observability** tool. It is for developers who want to understand what happened inside a long coding session.

The first release focuses on one source and one promise. It reads Codex data already visible on the local machine, keeps source files read-only, and preserves location metadata so a visual event can be traced back to its source record.

This is an independent community project. It is not an official OpenAI or Codex product.

## Why this project exists

| Question | Planned answer |
| --- | --- |
| What happened during a long session? | A chronological timeline of messages, responses, tool calls, commands, results, errors, and file changes. |
| Why did an agent branch or retry? | A parent-child session tree and execution graph for event relationships. |
| Where did a failure start? | Searchable errors, command output, tool-call traces, and source locations. |
| Can local work stay local? | The design is local-first and starts from files already on the machine. |
| What changed after a Codex update? | Versioned parser adapters, compatibility status, and preservation of unknown records. |

## Current status

A design direction is not presented as a shipped feature.

| Area | Status | Evidence |
| --- | --- | --- |
| Product specification and roadmap | Available | Product boundaries and milestones are documented. |
| Architecture and compatibility plan | Available | Data flow, parser strategy, and update boundaries are documented. |
| Repository checks | Available | The npm run check command verifies the public project skeleton. |
| Codex rollout reader | Planned | JSONL and JSONL.Zstandard streaming reader is on the roadmap. |
| Event normalization and index | Planned | Canonical events, SQLite, and FTS5 search are planned. |
| Real-time observation | Planned | File watching and incremental event delivery are planned. |
| Timeline and session tree UI | Planned | The visual product surface is not shipped in this foundation release. |
| Animated graph and 3D view | Planned | Interaction and rendering directions are documented for a later milestone. |
| Windows, macOS, Linux, CLI, and local web outputs | Planned | Each target will be marked supported only after testing. |

## Planned product experience

### Session overview

Filter locally visible Codex sessions by project, date, model, tools, status, and errors.

### Live timeline

Follow appended records while a session writes to disk. Partial JSON lines and parser warnings should be visible without breaking the view.

### Tool-call trace

Inspect the chain from user message to model response, tool call, command output, file change, error, retry, and final result.

### Agent tree and execution graph

Understand parent and child sessions, parallel branches, waiting states, failures, and recovery paths.

### Detail inspector

Open event metadata, JSONL ordinal, and byte offset when that evidence is available.

### Optional 3D mode

Use a lightweight 3D scene for large session graphs. This is a planned visualization layer, not a requirement for the core viewer.

## Data sources and compatibility boundary

- **Primary sources** are persisted Codex rollout JSONL and JSONL.Zstandard files under the local Codex home.
- **Optional metadata sources** include session_index.jsonl, state_5.sqlite, and thread_history_1.sqlite for listing, filtering, turn metadata, and parent-child relationships.
- **SQLite is an accelerator**, not the only source of truth. An index can be deleted and rebuilt from source records.
- **Only persisted and visible data is in scope.** Server-side state, deleted sessions, and data outside current permissions are outside the promise.
- **Encrypted reasoning fields may remain partial.** The viewer can show locally available summaries and metadata without claiming to decode unavailable content.
- **Replay means event replay.** The default behavior reconstructs a timeline. It does not re-run historical commands or modify source sessions.
- **Forward compatibility is best effort.** Unknown records should be preserved and marked with a compatibility status. Future formats still require fixtures and verification.

Read the [Codex compatibility strategy](./docs/COMPATIBILITY.md).

## Architecture

~~~mermaid
flowchart LR
    A[Persisted Codex rollout files] --> B[Streaming reader]
    C[Optional SQLite metadata] --> D[Metadata adapter]
    B --> E[Versioned parser adapters]
    D --> E
    E --> F[Canonical event model]
    F --> G[Rebuildable local index]
    F --> H[Incremental event stream]
    G --> I[Search and filters]
    H --> J[Timeline and graph UI]
    I --> J
~~~

The format-sensitive reader stays independent from the visualization layer.

- **Reader and parser** handle JSONL, Zstandard, partial lines, malformed records, and version markers.
- **Canonical events** represent messages, tools, commands, files, agents, errors, tokens, and source locations.
- **Index and search** accelerate browsing without replacing original records.
- **UI and animation** render records and never execute record content.

See [architecture documentation](./docs/ARCHITECTURE.md).

## Planned technology stack

| Layer | Direction | Responsibility |
| --- | --- | --- |
| Core reader | Rust | Streaming files, decompression, parsing, source locations, and low-overhead watching. |
| Desktop shell | Tauri 2 | Lightweight local desktop distribution. |
| Interface | React and TypeScript | Lists, timelines, inspector, filters, and accessibility. |
| Motion | Motion and SVG | State transitions, playback, and reduced-motion support. |
| Graph | React Flow and D3 | Session trees and tool-call graphs. |
| 3D | Three.js and React Three Fiber | Optional spatial view for large sessions. |
| Index | SQLite and FTS5 | Rebuildable local index and full-text search. |
| Performance | TanStack Virtual | Long-session virtualization. |

These are planned components, not shipped runtime dependencies in this foundation release.

## Development check

The current repository has a verified structure check. It does not start a viewer yet.

### Prerequisites

- Node.js 20 or newer
- Git

### Run the check

~~~bash
git clone https://github.com/bydxy/agent-session-viewer.git
cd agent-session-viewer
npm run check
~~~

Expected output:

~~~text
Repository checks passed. Verified 13 required files and bilingual README markers.
~~~

Future CLI and desktop commands will be documented here after implementation and testing.

## Repository layout

The current repository contains documentation, assets, and checks. This is the planned product layout.

~~~text
agent-session-viewer/
├── apps/              # planned CLI, desktop, and local web apps
├── crates/            # planned Rust core and Codex adapters
├── packages/          # planned React UI and visualization packages
├── assets/            # brand and concept artwork
├── docs/              # roadmap, architecture, compatibility
├── scripts/           # repository checks
└── tests/             # planned sanitized fixtures and tests
~~~

## Privacy and security

The project is designed for local inspection of developer-owned records.

### Planned safeguards

- Read source files and local databases without modifying them.
- Treat messages, tool arguments, command output, and file content as untrusted text.
- Never execute a command found inside a session record.
- Keep raw sessions local by default and avoid background telemetry.
- Hide or redact account identifiers, absolute paths, Git remotes, tokens, keys, and sensitive parameters before export.
- Keep public fixtures manually sanitized. Never commit real sessions, credentials, patient data, or private repository URLs.
- Make export an explicit user action.

Redaction cannot guarantee detection of every secret. Review exported files before sharing them. Report security issues through [SECURITY.md](./SECURITY.md).

## Roadmap

### Foundation

- [x] Product name, positioning, MIT license, and repository governance
- [x] Codex-only scope and local compatibility boundary
- [x] Architecture, compatibility, security, and contribution documents
- [x] AI-generated brand icon and concept preview

### MVP reader

- [ ] Discover local Codex home and persisted sessions
- [ ] Stream JSONL and JSONL.Zstandard
- [ ] Normalize metadata, events, tools, files, agents, errors, and token usage
- [ ] Preserve unknown records, malformed lines, and source locations
- [ ] Build rebuildable SQLite and FTS5 indexes

### MVP viewer

- [ ] Session list, search, filters, and source-aware timeline
- [ ] Real-time file watcher for active sessions
- [ ] Agent tree and tool-call graph
- [ ] Export explicitly selected, redacted reports

### Productization

- [ ] Animated timeline and execution graph
- [ ] Optional 3D session view
- [ ] Windows, macOS, Linux, CLI, and local web builds
- [ ] Application update channel and separate parser compatibility updates
- [ ] Performance, accessibility, and fixture-based regression matrix

See the full [development roadmap](./docs/ROADMAP.md).

## Contributing

You can contribute code, sanitized fixtures, parser observations, design feedback, documentation, and tests.

1. Read [CONTRIBUTING.md](./CONTRIBUTING.md).
2. Check open issues before starting a large change.
3. Never upload private Codex sessions. Use a minimal, manually sanitized fixture.
4. Include a test or reproducible check with behavior changes.
5. Keep parser changes separate from UI changes when possible.

The project follows the [Code of Conduct](./CODE_OF_CONDUCT.md).

## Frequently asked questions

### Can it read Codex sessions from the cloud?

No. The project is scoped to records visible and already persisted on the current machine.

### Does it decode a complete private chain of thought?

No such guarantee is made. It can only display content that is present and locally readable.

### Will it execute historical commands?

No. Planned replay reconstructs an event timeline and does not execute historical commands by default.

### Will it change my Codex files?

The design is read-only for source sessions. The foundation release does not yet ship the reader runtime.

### Is this an official Codex tool?

No. Agent Session Viewer is an independent community project.

## License

Agent Session Viewer is released under the [MIT License](./LICENSE).

If this project helps you understand an AI coding session, star the repository and follow the reader, parser, and timeline milestones. If you have a Codex format sample, contribute a sanitized fixture instead of uploading a private session.

## 中文说明

中文完整介绍请阅读 [README.zh-CN.md](./README.zh-CN.md)。

