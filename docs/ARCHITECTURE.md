# Architecture

This document defines the target architecture for Agent Session Viewer. It separates **format-sensitive ingestion** (Rust) from **presentation** (2D/3D UI, Desktop, CLI, Web) around a single **Canonical Event Model**.

## System Overview

```mermaid
flowchart TB
    subgraph Sources["Local Codex Data (Read-Only)"]
        R["rollout JSONL / .jsonl.zst"]
        I["session_index.jsonl"]
        S["state_5.sqlite / thread_history"]
    end

    subgraph Core["agent-core (Rust)"]
        D["Source Detector"]
        P["Versioned Codex Parser"]
        N["Canonical Event Model"]
        X["SQLite + FTS5 Indexer"]
        W["File Watcher & Offset Tracker"]
        B["Event Bus"]
        E["Redaction & Exporter"]
    end

    subgraph Clients["Thin Clients & Shared UI"]
        DT["agent-desktop (Tauri 2)"]
        WB["agent-web (React + TS)"]
        CL["agent-cli"]
    end

    R --> D
    I --> D
    S --> D
    D --> P
    P --> N
    N --> X
    N --> W
    W --> B
    B --> DT
    B --> WB
    X --> DT
    X --> WB
    X --> CL
    N --> E
```

## Core Principles

1. **Rollout files are the source of truth**
   `sessions/**/*.jsonl` and `.jsonl.zst` define the session record. `session_index.jsonl` and Codex's internal SQLite files (`state_5.sqlite`, `thread_history`) act strictly as optional metadata accelerators.

2. **SQLite is a rebuildable index**
   The viewer maintains its own local SQLite + FTS5 database for fast session listing, full-text search, and aggregations. It stores file identity, `mtime`, `byte_offset`, and `parser_version`. Dropping the database and rescanning from disk always recovers full state.

3. **Incremental reads with crash-safe offsets**
   Every parsed event retains `{ file, line, byte_offset }`. Active sessions resume from the last committed byte offset, buffer incomplete trailing lines, and detect file truncation or rotation so the index never corrupts.

4. **2D-first UI, replaceable 3D layer**
   - **2D Timeline (Default)**: Designed for high-density reading — virtualized lists, keyboard navigation, inline tool/error filters, and on-demand raw JSON inspection.
   - **Agent & Tool Graph**: Visualizes parent/sub-agent branches, retries, and tool execution chains.
   - **3D View (Optional)**: Consumes canonical events only. Never parses files, never touches SQLite, and falls back to the 2D view when WebGL is unavailable.

## Process Boundaries

| Crate / Package | Responsibility | Must NOT Do |
| --- | --- | --- |
| `agent-core` | File discovery, streaming JSONL/Zstd decode, canonical normalization, SQLite/FTS5, file watching, redaction | Mutate Codex files, execute logged commands, hold UI state |
| `agent-desktop` | Tauri 2 window lifecycle, IPC commands, event forwarding, updates | Parse rollout files in JS/TS, bypass `agent-core` |
| `agent-web` | Local HTTP/SSE client and shared React UI components | Direct filesystem access or command execution |
| `agent-cli` | Headless scan, search, diagnostics, and redacted export | Diverge from the canonical event schema |

## Security & Sanitization Boundary

- **Read-only access**: Source files are opened read-only.
- **Untrusted data**: Record fields, shell arguments, and command outputs are treated as untrusted text — never evaluated or executed.
- **Redaction before export**: Account identifiers, absolute workspace paths, Git remotes, API keys, tokens, and authorization headers are scrubbed prior to leaving the local viewer via export.
