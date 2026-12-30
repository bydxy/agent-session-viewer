# 开发路线图（Roadmap）

本路线图采用**实证准入原则**：任何特性仅当“核心代码实现 + 脱敏 Fixture 自动化测试 + 目标平台实际运行验证”全部通过后，才能从 `Planned` 标记为 `Supported`。

---

## 里程碑规划

### 阶段 0 — 仓库初始化基线 *（已完成）*
- [x] 中英文项目主页（`README.md`、`README.zh-CN.md`）与视觉资产生成
- [x] MIT 开源协议、`SECURITY.md`、`CONTRIBUTING.md`、`CODE_OF_CONDUCT.md`
- [x] 初始仓库结构自动检查（`npm run check`）与 GitHub CI 工作流

### 阶段 1 — 工程规范、UI Design System 与多智能体协同基线 *（当前阶段）*
- [x] 系统架构与模块边界规范（[ARCHITECTURE.md](./ARCHITECTURE.md)）
- [x] Rust / TS / CSS / Git 编码、安全隐私、性能与测试门禁规范
- [x] 量化 `--asv-*` Design Tokens、19 个公共组件规范与三栏桌面 UX 规范
- [x] Gemini 与最多 10 路并行 Codex 的 Worktree 协同、接口冻结与交叉审查机制
- [x] **阶段准出条件**：通过全套文档一致性检查、`npm run check` 与 `git diff --check`，经项目负责人审阅确认后正式开启阶段 2

### 阶段 2 — `agent-core` 核心底座：流式读取、规范事件模型与可重建索引 *（已完成）*
- [x] **Wave 2A（基础骨架与样例集）**：建立 Cargo Workspace（`crates/agent-core`、`crates/agent-cli`）、冻结 `model.rs`（`CanonicalEvent`、`SourceLocation`、`CompatibilityStatus`）与 `fixtures/sanitized/` 脱敏样例集
- [x] **Wave 2B（核心能力并行建设）**：
  - `CODEX_HOME` 只读自动探测（显式环境变量与 `~/.codex` 回退，隔离测试验证）
  - 流式 `.jsonl` 与 `.jsonl.zst`（Zstd）版本化解析器，兼容空文件、半行、损坏 JSON（`parse_error`）与未知类型降级展示
  - SQLite + FTS5（`content=''`、`detail='none'`）可重建索引、字节偏移状态表与一键全量重建
  - 脱敏规则引擎 `redact`（路径缩短、密钥模式掩码、协议位置限定豁免与工具入参字符串化 JSON 脱敏）
- [x] **阶段验收**：`cargo fmt`、`cargo clippy -D warnings`、`cargo test`、只读文件防写守卫与 50k/100k 事件解析建库压测通过

### 阶段 3 — 实时文件监听与增量事件总线 *（已完成）*
- [x] 文件系统监听与防抖调度（精确区分新增追加、半行缓冲、日志截断与轮转重置）
- [x] 基于已持久化 `byte_offset` 的 `< 10 ms` 增量续读（不重复解析整文件）
- [x] Tokio 有界队列 + 时间窗批处理合并事件总线
- [x] 只读读取 `session_index.jsonl` 与 Codex 辅助元信息

### 阶段 4 — Tauri 2 桌面宿主与极简 2D 共享界面 *（已完成）*
- [x] **Wave 4A（骨架与共享 UI）**：搭建 `apps/desktop`（Tauri 2 Capabilities/CSP、单实例、自定义标题栏）、`apps/web` 与 `packages/ui`（实现 `--asv-*` Tokens 与全部 19 个公共组件）
- [x] **Wave 4B（核心业务视图）**：
  - 三栏自适应工作区（可拖拽 Sidebar + 居中 2D Timeline + 可折叠 Inspector）
  - 虚拟滚动时间线（承载 10,000+ 条事件保持高帧率）、按需展开 `raw` JSON / Code / Diff
  - 实时跟随尾部（Follow Tail）与用户上滚自动暂停机制（零跳动滚动）
  - 跨会话 FTS5 检索与命中上下文局部回读、脱敏导出预览（JSON / Markdown）
- [x] **阶段验收**：Playwright 跨主题/多分辨率与中文长标题 UI 自动化、Windows 实机窗口截图走查、`TTI < 600 ms` 与 100k 后端峰值 `20.88 MB RSS` 实测达标

### 阶段 5 — `agent-cli`、高级可视化与跨平台打包验证 *（进行中）*
- [x] `agent` CLI 子命令（`scan`、`search`、`stats`、`export`、`doctor`、`rebuild-index`、`serve`）
- [x] 子 Agent 会话分支树与工具执行链路展示
- [x] 按需懒加载可选 3D 空间视图（严格消费 `CanonicalEvent`，无 WebGL 自动回退 2D）
- [x] Windows 10/11 可复现 Release 构建、安装包生成与实机安装运行卸载验证（macOS / Linux 安装包待在对应宿主机实测后方可标为已支持）
- [x] CI 工作流配置（`.github/workflows/ci.yml` 与 `.github/workflows/release.yml`）与解析器兼容回归测试

---

## 版本发布策略

- **v0.1.0**：`agent-core` 只读流式读取、Canonical Event Model、SQLite/FTS5 可重建索引，以及具备虚拟滚动的 2D 时间线桌面骨架。
- **v0.2.0**：实时字节偏移追尾监听、工具调用链路、错误快速跳转与子 Agent 分支结构。
- **v0.3.0**：脱敏预览与导出（JSON/Markdown）、跨会话高亮检索、`agent` CLI 常用命令与可选 3D 视图。
- **v0.4.0+**：多平台签名安装包、完整性能/视觉自动化矩阵与独立升级的新版 Codex 解析器兼容包。
