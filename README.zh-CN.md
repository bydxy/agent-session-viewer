<div align="center">
  <img src="./assets/agent-icon.png" alt="agent会话展示" width="88" />
  <h1>agent会话展示</h1>
  <p><strong>Agent Session Viewer</strong> — 本地优先的 Codex 会话可观测工具</p>
  <p>
    <a href="./README.md">English</a> ·
    <a href="./docs/ARCHITECTURE.md">架构设计</a> ·
    <a href="./docs/ROADMAP.md">开发路线</a> ·
    <a href="./docs/COMPATIBILITY.md">兼容策略</a> ·
    <a href="./CONTRIBUTING.md">参与贡献</a>
  </p>
  <p>
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square&color=1f2937" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/scope-仅支持%20Codex-0f766e?style=flat-square" alt="Codex" />
    <img src="https://img.shields.io/badge/stage-文档与架构基线-334155?style=flat-square" alt="文档基线" />
  </p>
</div>

<p align="center">
  <img src="./assets/agent-hero.png" alt="agent会话展示 2D 时间线界面预览" width="880" />
</p>
<p align="center"><sub>概念设计预览：三栏式 2D 时间线与事件检查器。</sub></p>

---

**agent会话展示**（Agent Session Viewer）将本机已落盘的 **Codex** 会话日志整理为可检索的时间线记录，方便直接回看提示词、工具调用、命令输出、错误重试、子 Agent 分支与 Token 消耗，同时保证原始会话文件不被改动。

> [!NOTE]
> 仓库当前处于**架构与文档基线阶段**（`npm run check`），实现进度见 [docs/ROADMAP.md](./docs/ROADMAP.md)。本项目为独立社区项目，与 OpenAI 无关。

## 设计目标

- **高吞吐与低占用** — 计划采用 Rust 流式解析核心（`agent-core`）、字节偏移增量读取与可重建的 SQLite + FTS5 索引，搭配 Tauri 2 桌面壳以保持大日志下的响应速度。
- **2D 优先的阅读视图** — 默认采用高对比、结构清晰的 2D 时间线，通过虚拟滚动承载万级以上事件，并按需展开原始 JSON 与源码偏移；3D 视图作为独立的可选渲染层，缺少 WebGL 时自动回退到 2D。
- **绝对只读、本地优先** — 不修改、不删除、不截断任何 Codex 文件，也不重新执行日志中的历史命令；默认本地处理、无后台遥测；界面展示、脱敏复制与导出均经过 `redact` 处理，文件导出需用户显式确认脱敏预览。
- **面向格式演进的容错** — 单行 JSON 损坏会生成可恢复的 `parse_error` 事件而不阻断后续解析；遇到未知记录类型或扩展字段时，保留原始记录并降级展示。

## 目标架构

桌面端、CLI 与本地 Web 端计划共用同一套 Rust Core 输出的规范化事件模型（Canonical Event Model）：

```mermaid
flowchart LR
    A["Codex Home<br/>sessions/**/*.jsonl / .jsonl.zst / session_index.jsonl"] --> B["crates/agent-core (Rust)<br/>流式解析 · 监听 · 索引"]
    B --> C["Canonical Event Model<br/>source.file · source.line · source.byte_offset"]
    C --> D["apps/desktop (Tauri 2)"]
    C --> E["apps/web (显式开启本地 HTTP / SSE)"]
    C --> F["crates/agent-cli"]
```

| 模块 | 技术方向 | 职责 |
| --- | --- | --- |
| `crates/agent-core` | Rust、SQLite (FTS5)、Zstd | 流式读取、版本化 Codex 解析器、字节偏移续读、文件监听、导出脱敏。 |
| `apps/desktop` | Tauri 2、React、TypeScript | 原生桌面窗口、IPC 实时推送、本地索引同步更新。 |
| `apps/web` | React、TypeScript、TanStack Virtual | 共享 UI（`packages/ui`）：2D 时间线、Agent 会话树、工具链视图与可选 3D 视图（HTTP/SSE 仅按需显式开启）。 |
| `crates/agent-cli` | Rust | 命令行扫描、检索、诊断与脱敏导出。 |

完整模块边界、实时管线与数据一致性约定见 [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md)。

## 数据与隐私边界

- **数据源范围**：首个版本仅支持本机已落盘且当前用户可见的 **Codex** 会话（`CODEX_HOME` / `~/.codex`）。
- **唯一事实来源**：Rollout 文件（`sessions/**/*.jsonl`、`.jsonl.zst`）是事实来源；本地 SQLite 仅作检索加速层，可随时删除并重建。
- **不可信文本原则**：会话中的命令输出与参数只作纯文本渲染，永不执行。
- **展示与导出脱敏**：界面展示、剪贴板快捷脱敏复制与导出默认移除或替换账号标识、本机绝对路径、Git 远程地址、Token 与密钥；导出前必须显式确认脱敏预览并在分享前人工复核。

详见 [docs/COMPATIBILITY.md](./docs/COMPATIBILITY.md)、[SECURITY.md](./SECURITY.md) 与 [docs/SECURITY.md](./docs/SECURITY.md)。

## 仓库检查

环境要求：Node.js 20+ 与 Git。

```bash
git clone https://github.com/bydxy/agent-session-viewer.git
cd agent-session-viewer
npm run check
```

## 参与贡献与协议

欢迎提交脱敏 fixture、格式兼容性观察与代码实现。贡献前请阅读 [CONTRIBUTING.md](./CONTRIBUTING.md) 与 [AGENTS.md](./AGENTS.md)——**严禁提交真实 Codex 会话、账号信息、密钥或本机绝对路径**。

本项目采用 [MIT License](./LICENSE) 开源。
