<div align="center">
  <img src="./assets/agent-icon.png" alt="agent会话展示" width="88" />
  <h1>agent会话展示</h1>
  <p><strong>Agent Session Viewer</strong> — 快速、本地优先的 Codex 会话可观测工作台</p>
  <p>
    <a href="./README.md">English</a> ·
    <a href="./docs/ARCHITECTURE.md">架构设计</a> ·
    <a href="./docs/DEVELOPMENT.md">开发指南</a> ·
    <a href="./docs/PERFORMANCE.md">性能实测</a> ·
    <a href="./docs/COMPATIBILITY.md">兼容策略</a> ·
    <a href="./CONTRIBUTING.md">参与贡献</a>
  </p>
  <p>
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square&color=1f2937" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/release-v0.1.1-1f6feb?style=flat-square" alt="v0.1.1" />
    <img src="https://img.shields.io/badge/scope-仅支持%20Codex-0f766e?style=flat-square" alt="Codex" />
    <img src="https://img.shields.io/badge/desktop-Windows%20Tauri%202-334155?style=flat-square" alt="Windows Tauri 2" />
  </p>
</div>

<p align="center">
  <img src="./assets/agent-hero.png" alt="agent会话展示 2D 时间线工作台" width="880" />
</p>
<p align="center"><sub>三栏式桌面工作台实景预览：虚拟化会话侧边栏、2D 执行时间线与按需展开检查器。</sub></p>

---

**agent会话展示**（Agent Session Viewer）将本机已落盘的 **Codex** 会话日志（`CODEX_HOME` / `~/.codex`）索引为可检索、可回放、可审计的工程时间线。项目基于 Rust、Tauri 2、SQLite FTS5、React、TypeScript 与 TanStack Virtual 构建，支持在不改动任何源文件的前提下查看提示词、工具调用、命令输出、错误重试、子智能体调用链与 Token 统计。

> [!NOTE]
> 本项目为独立社区开源项目，与 OpenAI 无关。Windows 桌面端（`.exe`、NSIS/MSI 安装包）、`agent` CLI 与本地只读 Web 模式已完成沙箱实测；macOS 与 Linux 安装包尚未在对应宿主机上实测。

## 核心能力

- **绝对只读源数据**：永不写入、修改、截断或删除 `CODEX_HOME` 下的原始日志，也永不重放历史命令；界面展示、快捷复制与文件导出均通过 `redact` 脱敏引擎，文件导出前强制要求确认脱敏预览并禁止写入 `CODEX_HOME`。
- **流式分块解析核心（`agent-core`）**：支持 `.jsonl` 与 `.jsonl.zst`（Zstandard）按 `1,000` 条分块流式解析、基于字节偏移的毫秒级增量追尾、以及可随时重建的 WAL SQLite + `events_fts`（`content=''`, `detail='none'`），10 万事件建库峰值内存稳定在 **约 21 MB RSS**。
- **2D 优先工作台与按需 3D 层**：原生无边框浅/深色桌面界面（适配 `1280×820` 至 `720×520` 与 Windows HiDPI），内置 **English / 简体中文** 实时切换（默认英文）；虚拟时间线承载万级事件仅挂载 `14–23` 个 DOM 节点；内置 `Ctrl+K` 全局全文检索、多智能体调用关系图、SQL 聚合统计面板，以及独立分包懒加载的可选 3D 视图（无 WebGL 自动回退 2D）。
- **非阻塞后台流式索引**：启动时仅毫秒级打开 WAL SQLite（`811` 文件 / `1.914 GB` 隔离压测窗口 `167 ms` 秒开），按最新会话倒序流式入库并实时增量渲染，建库全程不阻塞 UI 交互。
- **面向格式演进的容错**：单行 JSONL 损坏会发出可恢复的 `parse_error` 事件而不中断读取；未知顶层记录类型或扩展字段完整保留于 `raw` 与 `extensions` 中降级查看。

## 技术架构

桌面端、CLI 与显式开启的本地只读 HTTP/SSE Web 模式共用同一套 `crates/agent-core` 事件模型与索引底座：

```mermaid
flowchart LR
    A["Codex Home（绝对只读）<br/>sessions/**/*.jsonl / .jsonl.zst / session_index.jsonl"] --> B["crates/agent-core (Rust)<br/>流式解析 · 监听 · 索引 · 脱敏"]
    B --> C["Canonical Event Model<br/>source.file · source.line · source.byte_offset"]
    C --> D["apps/desktop (Tauri 2)"]
    C --> E["crates/agent-cli (CLI & 127.0.0.1 HTTP/SSE)"]
    D --> F["apps/web + packages/ui (React / TS)"]
    E --> F
```

## 实测性能（Windows `--release`）

以下数据来自本机隔离临时目录中的 `--release` 基准测试与 Playwright 实测（见 `tests/rust/benchmark.py` 与 `tests/e2e/perf-10k.spec.ts`）：

| 测试场景 | 指标 | 实测结果 |
| --- | --- | --- |
| 10,000 事件（`1.79 MB` JSONL） | 全量扫描 / 重建索引 / 峰值 RSS | `2058.75 ms` / `1103.84 ms` / `20.11 MB` |
| 50,000 事件（`8.97 MB` JSONL） | 全量扫描 / SQL 统计 / 峰值 RSS | `4971.95 ms` / `124.38 ms` / `20.73 MB` |
| 100,000 事件（`17.94 MB` JSONL） | 全量扫描 / FTS5 搜索 / 峰值 RSS | `9590.78 ms` / `80.58 ms` / `20.88 MB` |
| 前端 10k 工作台 | 冷启动 TTI / 检索 RTT / 虚拟滚动帧率 | `290 ms` / `20.8 ms` / `139.6 fps` |
| 桌面端大容量归档（`811` 文件 / `1.914 GB`） | 原生窗口秒开 / 首批会话可见 / 中途退出 | `167 ms` / `125.66–129.46 ms` / `108 ms` |

完整优化前/后对比、架构原理与产物体积预算见 [docs/PERFORMANCE.md](./docs/PERFORMANCE.md)。

## 快速开始

### 从源码运行与构建

环境要求：Rust（`1.85+` / Cargo）、Node.js（`20+`）；构建 Windows 桌面端需 MSVC Build Tools 与 WebView2 Runtime。

```bash
git clone https://github.com/bydxy/agent-session-viewer.git
cd agent-session-viewer
npm ci

# 运行 CLI 检查与本地只读 Web 服务
cargo run -p agent-cli -- doctor
cargo run -p agent-cli -- scan --json
cargo run -p agent-cli -- search "cargo test"
cargo run -p agent-cli -- stats --json
cargo run -p agent-cli -- serve --port 4180 --web-dist apps/web/dist

# 构建 Tauri 2 桌面端与安装包
npx tauri build
```

### 全量验证命令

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

## 参与贡献与开源协议

提交代码或脱敏 Fixture 前请阅读 [CONTRIBUTING.md](./CONTRIBUTING.md)、[AGENTS.md](./AGENTS.md) 与 [SECURITY.md](./SECURITY.md)——**严禁提交真实 Codex 会话、账号信息、密钥或本机绝对路径**。

本项目采用 [MIT License](./LICENSE) 开源。
