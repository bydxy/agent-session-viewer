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
    <img src="https://img.shields.io/badge/release-v0.1.2-1f6feb?style=flat-square" alt="v0.1.2" />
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
> Community open-source project — not affiliated with OpenAI. On this `v0.1.2` Windows checkout after the final Round 7 code/test/doc edits, isolated Rust formatting/Clippy and full Debug + `--release` workspace tests (**94/94**: `agent-core` 77, `agent-desktop` 10, `agent-cli` 7), frontend typecheck/lint/Vitest (**51/51** across `14` files), Vite production build (`391.17 kB` main JS + lazy view chunks), Windows Tauri 2 release packaging (`3.69 MiB` NSIS / `5.34 MiB` MSI), NSIS silent install/launch/uninstall verification, Playwright E2E (**5/5**), CLI `10k`/`100k` benchmarks, and isolated `811`-file / `1.914 GB` benchmarks passed on the current application sources with source `SHA-256` immutability verified. Pending before tagging `v0.1.2`: Codex Round 8 `APPROVED` sign-off and cloud CI/Release runs. Non-Windows builds remain unverified locally.

## Key Capabilities

- **Strictly Read-Only Source Access**: Never creates, modifies, truncates, or deletes files in `CODEX_HOME`, and never executes logged commands. All inspected output, discovery warnings, error diagnostics, and exports pass through `redact` with mandatory manual preview confirmation and source-home confinement before disk writes.
- **Streaming Chunked Core (`agent-core`)**: Reads `.jsonl` and `.jsonl.zst` (Zstandard, with `O(1)`-memory pre-flight stream integrity validation before DB commit) in 1,000-event chunks using linear full-prefix `PrefixDigest` verification and WAL SQLite (`events_fts` with `content=''`, `detail='none'`) so 100k-event indexing stays around **44 MB Peak RSS** in Windows release runs.
- **2D-First Workbench**: High-contrast, borderless Light/Dark UI featuring an **English / 简体中文** switcher, TanStack Virtual lists, `Ctrl+K` cross-session FTS5 search with atomic snapshot paging and read-only symlink-confined snippets, sub-agent execution graph, token/tool analytics, a collision-safe project tree derived from redacted working directories, five derived 2D views (`Flow`, `Lanes`, `Waterfall`, `Files`, `Activity`) with accessible dual-encoded statuses, and an interactive `C001-C100` Component Gallery.
- **Non-Blocking Streaming Indexing**: Uses transactional WAL `ReadConnPool` reads, an OS-thread archive relay joined deterministically on every runtime, and a dedicated `DbWriteActor` actor, streaming recent sessions newest-first while background indexing finishes (`205 ms` native window open and `115.81–121.53 ms` first session batch in synthetic `1.914 GB` Windows runs).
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

## Benchmarks (`v0.1.2` Windows `--release`)

Measured on this `v0.1.2` Windows checkout using isolated synthetic fixtures (source `SHA-256` unchanged):

| Workload | Metric | Measured Result |
| --- | --- | --- |
| 10,000 events (`1.79 MB` JSONL) | Full scan / Rebuild / Peak RSS | `550.75 ms` / `547.59 ms` / `32.79 MB` |
| 100,000 events (`17.94 MB` JSONL) | Full scan / FTS5 Search / Peak RSS | `7422.28 ms` / `143.11 ms` / `44.11 MB` |
| Web / Virtualized UI (10k events) | Cold TTI / FTS RTT / Scroll FPS | `248 ms` / `17.9 ms` / `157.9 fps` |
| Desktop Large Archive (`811` files / `1.914 GB`) | Native Window / First Batch / Shutdown Abort | `205 ms` / `115.81–121.53 ms` / `236 ms` GUI (`4.78 ms` core) |

All benchmark fixtures and index databases stay strictly isolated outside `CODEX_HOME`. Non-Windows builds remain outside local verification.

See [docs/PERFORMANCE.md](./docs/PERFORMANCE.md) for the benchmark methodology and optimization notes. The current acceptance ledgers are [FEATURE_MATRIX.md](./docs/FEATURE_MATRIX.md), [INNOVATION_MATRIX.md](./docs/INNOVATION_MATRIX.md), [COMPONENT_MATRIX.md](./docs/COMPONENT_MATRIX.md), and [DATA_DIAGNOSTICS.md](./docs/DATA_DIAGNOSTICS.md). Items marked `Planned` remain unfinished.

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
