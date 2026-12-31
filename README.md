<div align="center">
  <img src="./assets/agent-icon.png" alt="Agent Session Viewer" width="88" />
  <h1>Agent Session Viewer</h1>
  <p><strong>agent会话展示</strong> — Fast, local-first observability for Codex sessions.</p>
  <p>
    <a href="./README.zh-CN.md">简体中文</a> ·
    <a href="./docs/ARCHITECTURE.md">Architecture</a> ·
    <a href="./docs/DEVELOPMENT.md">Development</a> ·
    <a href="./docs/PERFORMANCE.md">Benchmarks</a> ·
    <a href="./docs/COMPATIBILITY.md">Compatibility</a> ·
    <a href="./CONTRIBUTING.md">Contributing</a>
  </p>
  <p>
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square&color=1f2937" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/release-v0.1.1-1f6feb?style=flat-square" alt="v0.1.1" />
    <img src="https://img.shields.io/badge/scope-Codex-0f766e?style=flat-square" alt="Codex" />
    <img src="https://img.shields.io/badge/desktop-Windows%20Tauri%202-334155?style=flat-square" alt="Windows Tauri 2" />
  </p>
</div>

<p align="center">
  <img src="./assets/agent-hero.png" alt="Agent Session Viewer 2D timeline workbench" width="880" />
</p>
<p align="center"><sub>Three-pane desktop workbench: virtualized session browser, 2D execution timeline, and lazy JSON/diff inspector.</sub></p>

---

**Agent Session Viewer** (**agent会话展示**) indexes persisted **Codex** sessions on your machine (`CODEX_HOME` / `~/.codex`) into a searchable, chronological engineering workbench. Built with Rust, Tauri 2, SQLite FTS5, React, TypeScript, and TanStack Virtual, it lets you inspect prompts, tool calls, command outputs, errors, sub-agent trees, and token metrics without touching source files.

> [!NOTE]
> Community open-source project — not affiliated with OpenAI. Windows desktop (`.exe`, NSIS, MSI), `agent` CLI, and local Web views have been verified in sandboxed runs; macOS and Linux builds are not yet verified on native hosts.

## Key Capabilities

- **Strictly Read-Only Source Access**: Never creates, modifies, truncates, or deletes files in `CODEX_HOME`, and never executes logged commands. All inspected output and exports pass through `redact` with mandatory manual preview confirmation before disk writes.
- **Streaming Chunked Core (`agent-core`)**: Reads `.jsonl` and `.jsonl.zst` (Zstandard) rollouts in 1,000-event chunks using byte-offset incremental tracking and WAL SQLite (`events_fts` with `content=''`, `detail='none'`) so 100k-event indexing stays around **21 MB Peak RSS**.
- **2D-First Workbench + Optional 3D Layer**: High-contrast, borderless Light/Dark UI (`1280×820` to `720×520`) featuring an **English / 简体中文** switcher (`en` default), TanStack Virtual lists (`14–23` mounted DOM rows for 10,000 events), `Ctrl+K` cross-session FTS5 search with read-only byte-offset snippets, sub-agent execution graph, token/tool analytics, and lazy-loaded 3D view (`8.52 kB` async chunk with 2D WebGL fallback).
- **Non-Blocking Streaming Indexing**: Opens WAL SQLite in milliseconds (`167 ms` GUI window startup on an isolated `811`-file / `1.914 GB` benchmark) and streams recent sessions newest-first without locking UI reads while background indexing finishes.
- **Resilient Format Compatibility**: Single malformed JSONL lines emit recoverable `parse_error` events without halting ingestion; unknown top-level record types or payload fields preserve full `raw` JSON and `extensions`.

## Architecture

Desktop, CLI, and explicit local HTTP/SSE Web mode share one canonical event model and index engine inside `crates/agent-core`:

```mermaid
flowchart LR
    A["Codex Home (Read-Only)<br/>sessions/**/*.jsonl / .jsonl.zst / session_index.jsonl"] --> B["crates/agent-core (Rust)<br/>Stream · Parse · Watch · Index · Redact"]
    B --> C["Canonical Event Model<br/>source.file · source.line · source.byte_offset"]
    C --> D["apps/desktop (Tauri 2)"]
    C --> E["crates/agent-cli (CLI & 127.0.0.1 HTTP/SSE)"]
    D --> F["apps/web + packages/ui (React / TS)"]
    E --> F
```

## Verified Benchmarks (Windows `--release`)

Measured against synthetic isolated archives (`tests/rust/benchmark.py` and `tests/e2e/perf-10k.spec.ts`):

| Workload | Metric | Measured Result |
| --- | --- | --- |
| 10,000 events (`1.79 MB` JSONL) | Full scan / Rebuild / Peak RSS | `2058.75 ms` / `1103.84 ms` / `20.11 MB` |
| 50,000 events (`8.97 MB` JSONL) | Full scan / Stats SQL / Peak RSS | `4971.95 ms` / `124.38 ms` / `20.73 MB` |
| 100,000 events (`17.94 MB` JSONL) | Full scan / FTS5 Search / Peak RSS | `9590.78 ms` / `80.58 ms` / `20.88 MB` |
| Web / Virtualized UI (10k events) | Cold TTI / FTS RTT / Scroll FPS | `290 ms` / `20.8 ms` / `139.6 fps` |
| Desktop Large Archive (`811` files / `1.914 GB`) | Native Window / First Batch / Shutdown Abort | `167 ms` / `125.66–129.46 ms` / `108 ms` |

See [docs/PERFORMANCE.md](./docs/PERFORMANCE.md) for optimization history and bundle budgets.

## Quick Start

### Desktop App & CLI From Source

Requirements: Rust (`1.85+` / Cargo), Node.js (`20+`), and Windows 10/11 MSVC Build Tools + WebView2 Runtime (for Tauri builds).

```bash
git clone https://github.com/bydxy/agent-session-viewer.git
cd agent-session-viewer
npm ci

# Run CLI commands directly against CODEX_HOME (or --codex-home <path>)
cargo run -p agent-cli -- doctor
cargo run -p agent-cli -- scan --json
cargo run -p agent-cli -- search "cargo test"
cargo run -p agent-cli -- stats --json
cargo run -p agent-cli -- serve --port 4180 --web-dist apps/web/dist

# Build or run Tauri 2 desktop app
npx tauri build
```

### Verification Suite

```bash
npm run check
npm run lint
npx tsc --noEmit
npm test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npx playwright test
```

## Contributing & License

Please read [CONTRIBUTING.md](./CONTRIBUTING.md), [AGENTS.md](./AGENTS.md), and [SECURITY.md](./SECURITY.md) before opening a pull request — **never commit real Codex sessions, credentials, or local paths**.

Released under the [MIT License](./LICENSE).
