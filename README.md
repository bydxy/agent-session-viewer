<div align="center">
  <img src="./assets/agent-icon.png" alt="agent session viewer icon" width="128" />
  <h1>agent会话展示</h1>
  <p>Local real-time Codex session observability and visualization</p>
  <p>
    <a href="https://github.com/bydxy/agent-session-viewer/stargazers"><img src="https://img.shields.io/github/stars/bydxy/agent-session-viewer?style=flat-square&logo=github" alt="GitHub stars" /></a>
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square" alt="License" /></a>
    <a href="https://github.com/bydxy/agent-session-viewer/actions"><img src="https://img.shields.io/github/actions/workflow/status/bydxy/agent-session-viewer/ci.yml?style=flat-square&label=checks" alt="Checks" /></a>
    <a href="https://github.com/bydxy/agent-session-viewer/releases"><img src="https://img.shields.io/github/v/release/bydxy/agent-session-viewer?style=flat-square&label=release" alt="Release" /></a>
  </p>
  <p><strong>Codex sessions, made observable.</strong></p>
</div>

![agent session viewer preview](./assets/agent-hero.png)

> agent session viewer is a local-first tool for observing Codex sessions. It reads Codex records already written to the local machine and turns messages, tool calls, commands, file changes, sub-agents, errors, and token usage into searchable, replayable, real-time engineering records.

## Project status

This repository is in the foundation stage. Version one supports Codex only and prioritizes a stable reader, incremental indexing, real-time observation, polished animation, and long-term format compatibility. The desktop runtime and full UI will be delivered through the milestones below.

## Highlights

- **Real-time observation** watches active Codex sessions and streams new events and sub-agents
- **Session timeline** presents messages, commands, tools, file changes, errors, and results in order
- **Agent session tree** maps the main session, child agents, and branches
- **Animated execution graph** shows waiting, running, success, failure, and retry states
- **Optional 3D view** presents complex sessions with a three-dimensional node map
- **Cross-session search** searches titles, working directories, files, commands, tools, and errors
- **Compatibility protection** detects Codex versions and preserves unknown records with source locations
- **Local privacy** keeps raw sessions read-only and supports offline redaction
- **Multi-platform outputs** target Windows, macOS, Linux, CLI, and local web mode

## How it works

```mermaid
flowchart LR
    A[Codex rollout files] --> B[Codex Reader]
    C[state_5.sqlite] --> D[Metadata Index]
    B --> E[Versioned Parser]
    D --> E
    E --> F[Canonical Event Model]
    F --> G[SQLite + FTS5]
    F --> H[Realtime Event Bus]
    G --> I[Search API]
    H --> J[Timeline / Graph / 3D UI]
    I --> J
```

## Technology direction

### Core

- Rust Core
- Streaming JSONL and Zstandard readers
- SQLite and FTS5 incremental indexing
- File watching and a real-time event bus
- Versioned Codex Parser Adapters
- Source file, JSONL ordinal, and byte offset locations

### UI

- Tauri 2 desktop shell
- React and TypeScript
- Motion for page and node animation
- React Flow for the Agent graph
- D3 and SVG for the timeline
- Three.js and React Three Fiber for the optional 3D view
- ECharts for metrics
- TanStack Virtual for long-session virtualization

### Planned outputs

- Windows installer and portable build
- macOS application
- Linux AppImage or deb
- `agent` CLI
- Local web mode

## Quick start

The current repository stage provides structure checks:

```bash
npm run check
```

Planned commands:

```bash
agent scan
agent serve
agent open --session <session-id>
agent export --session <session-id> --format html
```

## Repository layout

```text
agent-session-viewer/
├── apps/
│   ├── agent-cli/
│   ├── agent-desktop/
│   └── agent-web/
├── crates/
│   ├── agent-core/
│   └── agent-codex/
├── packages/
│   ├── agent-ui/
│   └── agent-visuals/
├── assets/
├── docs/
├── fixtures/
├── scripts/
└── tests/
```

## Compatibility boundary

Version one reads Codex session files already written to the local machine. It does not promise access to server-side Codex state that was never persisted, has been removed, or is not visible to the local account. It does not re-run historical commands by default.

Rollout JSONL and JSONL.Zstandard remain the event sources. SQLite is used as a rebuildable index and metadata accelerator. Unknown events are retained and surfaced with a compatibility status instead of making the whole session disappear.

See [Codex compatibility strategy](./docs/COMPATIBILITY.md) for the detailed plan.

## Roadmap

- [x] Product positioning, brand assets, and MIT license
- [x] Codex-only data model and real-time observation direction
- [x] Rust Core, Tauri, React, and optional 3D technology direction
- [ ] JSONL and Zstandard streaming reader
- [ ] Codex event normalization and malformed-line tolerance
- [ ] SQLite incremental index and full-text search
- [ ] Real-time file watcher and event delivery
- [ ] Timeline, Agent tree, and tool-call graph
- [ ] 3D session view and animated playback
- [ ] Cross-platform builds, application updates, and parser updates

Read the full [development roadmap](./docs/ROADMAP.md).

## Open source

This project is released under the [MIT License](./LICENSE).

Contributions are welcome. Please read the [contribution guide](./CONTRIBUTING.md) and [security notes](./SECURITY.md) before opening an issue or pull request.

---

# 中文说明

## 项目简介

agent会话展示是一款面向 Codex 的本地实时会话观测与可视化工具。它读取已经落盘的 Codex 会话记录，把消息、工具调用、命令执行、文件变化、子 Agent、错误和 Token 使用量组织成可搜索、可回放、可实时观测的工程记录。

## 项目状态

当前仓库处于基础骨架阶段。第一版只支持 Codex，优先建设稳定读取协议、增量索引、实时事件管线、高级动画和长期格式兼容。完整桌面程序会按照路线图逐步实现。

## 主要能力

- **实时观测** 监听正在写入的 Codex 会话，并即时展示新事件和子 Agent
- **会话时间线** 按顺序查看消息、命令、工具、文件修改、错误和结果
- **Agent 会话树** 展示主会话、子 Agent 和分支关系
- **动画执行图** 展示等待、执行、成功、失败和重试状态
- **可选 3D 视图** 用三维节点和流动连线呈现复杂会话
- **跨会话搜索** 搜索标题、工作目录、文件、命令、工具和错误
- **兼容性保护** 识别 Codex 版本，保留未知事件和原始记录定位
- **本地隐私** 原始会话只读处理，默认支持脱敏和离线使用
- **多平台产物** 规划支持 Windows、macOS、Linux、CLI 和本地 Web 模式

## 技术路线

核心层使用 Rust Core，负责 JSONL 和 Zstandard 流式读取、SQLite/FTS5 增量索引、文件监听、实时事件总线和版本化 Codex Parser Adapter。

界面层使用 Tauri 2、React、TypeScript、Motion、React Flow、D3、Three.js、React Three Fiber、ECharts 和 TanStack Virtual。

## 兼容性边界

首个版本只读取本机已经落盘的 Codex 会话文件，不承诺访问 Codex 服务端未落盘、已清理或不可见的内部状态，也不默认重新执行历史命令。

rollout JSONL 和 JSONL.Zstandard 是主要事件来源。SQLite 用作可重建索引和元数据加速。解析器会保留无法识别的事件，并在界面中显示兼容性状态。

详细方案见 [Codex 兼容性策略](./docs/COMPATIBILITY.md)。

## 开发路线

- [x] 确定产品定位、品牌资产和 MIT 协议
- [x] 确定 Codex 专用数据模型和实时观测方向
- [x] 完成 Rust Core、Tauri、React 和 3D 视图技术路线
- [ ] 实现 JSONL 和 Zstandard 流式 Reader
- [ ] 实现 Codex 事件标准化和损坏行容错
- [ ] 实现 SQLite 增量索引和全文搜索
- [ ] 实现实时文件监听和事件推送
- [ ] 实现时间线、Agent 树和工具调用图
- [ ] 实现 3D 会话视图和动画回放
- [ ] 实现跨平台构建、应用更新和解析器更新

完整计划见 [开发路线图](./docs/ROADMAP.md)。

## 开源协议

本项目采用 [MIT License](./LICENSE)。

## 参与贡献

欢迎提交 Issue、改进解析器、补充脱敏样例和优化动画交互。请先阅读 [贡献指南](./CONTRIBUTING.md) 和 [安全说明](./SECURITY.md)。

