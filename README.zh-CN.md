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
    <img src="https://img.shields.io/badge/release-v0.1.2-1f6feb?style=flat-square" alt="v0.1.2" />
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
> 本项目为独立社区开源项目，与 OpenAI 无关。当前 `v0.1.2` 已在 Windows 本机 Round 7 最终源码上实际通过 Rust 格式化/Clippy 与全套 Debug + `--release` 工作区测试（**94/94**：`agent-core` 77、`agent-desktop` 10、`agent-cli` 7）、前端类型检查/Lint/Vitest（**51/51**，`14` 个文件）、Vite 生产构建（主包 `391.17 kB` + 懒加载视图分包）、仓库守卫、契约校验，并在当前应用源码上验证通过 Playwright E2E（**5/5**）、Windows Tauri 2 Release 打包（NSIS `3.69 MiB` / MSI `5.34 MiB`）、NSIS 静默安装/实机窗口/卸载清洗、CLI `10k`/`100k` 压测及 `811` 文件 / `1.914 GB` 隔离模拟压测（全程验证源文件 `SHA-256` 零修改）。打标发布 `v0.1.2` 前待完成 Codex 第 8 轮审查签字（`APPROVED`）与云端 CI/Release 流水线；非 Windows 平台构建尚未在本机覆验。

## 核心能力

- **绝对只读源数据**：永不写入、修改、截断或删除 `CODEX_HOME` 下的原始日志，也永不重放历史命令；界面展示、发现警告、错误诊断、搜索片段与文件导出均通过 `redact` 脱敏及符号链接隔离守卫，文件导出前强制要求确认脱敏预览并禁止写入 `CODEX_HOME`。
- **流式分块解析核心（`agent-core`）**：支持 `.jsonl` 与 `.jsonl.zst`（Zstandard，写入 SQLite 前先以 `O(1)` 内存流式校验完整压缩帧链路）按 `1,000` 条分块流式解析、基于线性增量全前缀 `PrefixDigest` 与字节偏移的增量追尾、以及可随时重建的 WAL SQLite + `events_fts`（`content=''`, `detail='none'`），Windows Release 下 10 万事件建库峰值内存稳定在 **约 44 MB RSS**。
- **纯二维工作台**：原生无边框浅/深色桌面界面，内置 **English / 简体中文** 实时切换；虚拟时间线、`Ctrl+K` 事务快照分页全文检索、多智能体调用关系图、SQL 聚合统计面板、无键名碰撞的脱敏工作目录项目树，以及具备双编码可访问状态的二维执行图谱（流程/泳道/瀑布/文件变更/活跃度）与覆盖 `C001-C100` 的交互组件画廊。
- **非阻塞后台流式索引**：基于独立写线程 `DbWriteActor`、WAL 事务化 `ReadConnPool` 及兼容全运行时（含 `CurrentThread`）同步退出的 OS 中继线程，启动秒开并按最新会话倒序流式入库，建库全程不阻塞 UI 交互（`1.914 GB` 隔离压测原生窗口 `205 ms` 秒开、首批会话 `115.81–121.53 ms` 可见）。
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

## 实测性能指标（`v0.1.2` Windows `--release`）

以下数据基于本轮 `v0.1.2` 隔离合成夹具在 Windows 宿主实测（源目录 `SHA-256` 零修改）：

| 测试场景 | 指标 | 实测结果 |
| --- | --- | --- |
| 10,000 事件（`1.79 MB` JSONL） | 全量扫描 / 重建索引 / 峰值 RSS | `550.75 ms` / `547.59 ms` / `32.79 MB` |
| 100,000 事件（`17.94 MB` JSONL） | 全量扫描 / FTS5 搜索 / 峰值 RSS | `7422.28 ms` / `143.11 ms` / `44.11 MB` |
| 前端 10k 工作台 | 冷启动 TTI / 检索 RTT / 虚拟滚动帧率 | `248 ms` / `17.9 ms` / `157.9 fps` |
| 桌面端大容量归档（`811` 文件 / `1.914 GB`） | 原生窗口秒开 / 首批会话可见 / 中途退出 | `205 ms` / `115.81–121.53 ms` / 桌面 `236 ms`（核心 `4.78 ms`） |

所有基准夹具与索引库均严格隔离在 `CODEX_HOME` 之外。非 Windows 构建尚未在本机覆验。

完整方法与历史优化记录见 [docs/PERFORMANCE.md](./docs/PERFORMANCE.md)。当前验收台账见 [FEATURE_MATRIX.md](./docs/FEATURE_MATRIX.md)、[INNOVATION_MATRIX.md](./docs/INNOVATION_MATRIX.md)、[COMPONENT_MATRIX.md](./docs/COMPONENT_MATRIX.md) 与 [DATA_DIAGNOSTICS.md](./docs/DATA_DIAGNOSTICS.md)。标记为 `Planned` 的条目仍未完成。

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
