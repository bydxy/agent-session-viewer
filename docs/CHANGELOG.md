# 功能变更记录（Changelog）

遵循 Keep a Changelog 规范记录每个里程碑与重要交付，所有条目的兼容性和性能数字均以实测为依据。

---

## [0.1.0] - 2026-12-30

### Added
- `T-501`：新增 GitHub Actions 双平台 CI（[ci.yml](../.github/workflows/ci.yml)）与 Tag 自动发布工作流（[release.yml](../.github/workflows/release.yml)），定稿双语 `README` 与全套运维文档。
- `T-403`：新增流式分块解析 API `parse_rollout_incremental_chunked`（1,000 条批处理提交）、`IndexStore::get_session_summary_by_source` 与纯 SQL 聚合 `IndexStore::compute_stats_overview`，并完成 10k/50k/100k `--release` 基准测试与 10k Playwright 虚拟滚动压测。
- `T-401`：建立 Playwright 端到端与双主题（Light/Dark）/ 多断点（`1280×820`、`760×540`、`720×520`）自动截图回归体系。
- `T-210`：新增跨层 IPC/HTTP 契约一致守卫脚本 `tests/rust/verify-contracts.mjs`、多套脱敏样例 SHA-256 只读防写集成测试及 `tests/rust/benchmark.py`。

### Fixed
- `T-402`：修复受限 Windows 环境中 `app_data_dir()` 失败导致启动崩溃的问题（增加 `ASV_DATA_DIR` 与系统环境变量回退）；修正桌面窗口控制栏 Maximize/Restore 图标、`Sessions` 侧边栏标题行与历史会话首次打开定位。
- `T-401`：修复 `/api/stats` 热轮询、SQLite 空时间戳排序前置、紧凑视图首屏状态及多处响应样式细节。
- `T-210`：补齐 `function_call.arguments` 内嵌字符串化 JSON 脱敏规则并修复二次脱敏计数幂等。
- `T-403`：限制 `TimelineWorkspace` 首帧未完成测量前的虚拟列表回退渲染上限为 60 条，避免 10k 数据首帧 DOM 卡顿。

---

## [0.1.0-alpha] - History

### Added
- `T-301`：完成 `apps/desktop`（Tauri 2 薄宿主），落地 13 个 `async` + `spawn_blocking` IPC 命令、`archive://updated` watcher 事件桥、单实例锁、WorkArea 校验窗口恢复、Windows 自定义无边框标题栏、`window_min(z)` 缩放约束与安全 URL/目录启动。
- `T-209`：完成 `crates/agent-cli` 命令行（`scan`/`search`/`stats`/`export`/`rebuild-index`/`doctor`）与只读 `127.0.0.1` 本地 Web SSE 服务（`Host`/`Origin` DNS Rebinding 防护、精确 MIME 静态服务与路径规范化防穿越）。
- `T-307`：通过 `@asv/ui/timeline3d` 子路径导出与动态 `import()` 分包合入可插拔 3D 空间时间线视图（支持无 WebGL 自动回退 2D、`data-theme` 实时取色同步、Windows HiDPI 百分比标签定位与不可见休眠）。
- 主工作台集成（`App.tsx`）：接入三栏自适应布局、`960px`/`1120px` 抽屉/停靠响应、Windows 44px 无边框窗口控制、快捷键与非伪造冷启状态页，并打通 `Timeline` / `Agents` / `Analytics` / `3D` 四视图切换。
- `T-208`：实现 Tokio 防抖监听与增量追尾引擎（`crates/agent-core/src/watcher.rs`），支持半行缓冲、截断/轮转重建、有界事件总线与优雅停机。
- `T-304`：实现虚拟化会话侧边栏 `SessionSidebar`（冷启动/索引中/显式错误/只读页脚）与防竞态全局/会话内 FTS5 搜索面板 `GlobalSearchPanel`。

### Fixed
- 修复 SQLite FTS5 `detail='none'` 在检索含 `_` / `-` 复合标识符时报错问题：按词元切分并显式引号 `" AND "` 构造 FTS 查询表达式（`crates/agent-core/src/index/mod.rs`）。
- `T-306`：实现真实统计与文件变更看板 `AnalyticsDashboard`、设置中心 `SettingsPanel`（全自定义 `Select`）与强制脱敏预览确认导出流 `ExportPreviewDialog`。
- `T-305`：实现 2D `@tanstack/react-virtual` 动态测量虚拟时间线 `TimelineWorkspace`（含 Follow Tail 防跳动与大文本折叠）、多智能体调用链 `MultiAgentPanel` 及按需懒加载 Raw JSON 检查器 `EventInspectorPanel`。
- `T-204`：实现版本化流式 JSONL/Zstd 解析引擎（`crates/agent-core/src/parser/mod.rs`），支持 8MB 单行上限保护、唯一工具输出事件 ID 消除主键冲突、增量偏移续读 `parse_rollout_incremental_with_session`、顶层 `timestamp` 与 `token_count.info` 变体识别及半行/`parse_error`/未知字段保留。
- `T-303`：建立前端 1:1 `CanonicalEvent`/IPC 严格 TS 类型、Tauri 2（含原生 `transformCallback` 与 `plugin:event|listen` 回退）/ HTTP SSE / 内存三端服务层、`RequestSequencer` 防竞态与全局快捷键/偏好设置 Hook。
- Tauri 2 桌面宿主骨架与离线锁（`apps/desktop/src-tauri` 与 `Cargo.lock` 354 包）。
- `T-206`：实现位置限定脱敏引擎（`redact.rs`）与预览确认原子导出（`export.rs`），严防工具参数藏匿密钥豁免，拒绝向 `CODEX_HOME` 写盘。
- `T-205`：实现可重建 WAL SQLite + 增量 FTS5 索引引擎（`index/mod.rs`、`content='', detail='none'`、字节偏移追踪、中英文双字切片检索与局部 `seek` 回读）。
- `T-203`：实现只读 `CODEX_HOME` 探测与源产物枚举（`discovery.rs`），支持环境变量/主目录优先级解析、符号链接拦截、确定性 `file_key` 与严格只读保障。
- `T-302`：初始化前端 Monorepo（`packages/ui` 与 `apps/web`），实现全套 `--asv-*` Tokens（Light/Dark、`html.win`、`--asv-dpx`/`--asv-scrollbar-w`）、19 个公共基础/业务组件与静态视觉红线测试。
- `T-207`：实现 `crates/agent-core/src/stats.rs` 真实统计聚合与纯整数 RFC3339 会话耗时计算（缺失字段严格保留 `None`/未知计数）。
- `T-202`：建立 `fixtures/sanitized/` 脱敏 Codex 测试样例集（含基础回合、工具调用、子智能体、Zstd 压缩、空文件/半行/损坏行/未知事件、脱敏回归样例、`state_5.sqlite` 样例及确定性 10k/100k 压测脚本）。
- `T-201`：建立 Rust Workspace（`crates/agent-core`、`crates/agent-cli`），冻结核心数据结构（`CanonicalEvent`、`SourceLocation`、`CompatibilityStatus`、`EventStatus`、`SessionSummary`、`SessionDetailPage`、`SearchHit`、`AppDiagnostics`、`ExportPreview`、`StatsOverview`、`SessionSourceAdapter`、`CoreError`）并通过严格静态门禁与单元测试。
- 完成阶段 1 全套工程与设计系统规范基线（`AGENTS.md`、`GEMINI.md`、`ARCHITECTURE.md`、`CODE_STANDARDS.md`、`DESIGN_SYSTEM.md`、`DESIGN_TOKENS.md`、`UI_COMPONENTS.md`、`UX_GUIDELINES.md`、`PERFORMANCE.md`、`SECURITY.md`、`TESTING.md`、`AGENT_WORKFLOW.md`、`DEVELOPMENT.md`、`DECISIONS.md`、`ROADMAP.md`）。
- 升级仓库静态守卫 [scripts/check-repository.mjs](../scripts/check-repository.mjs) 与 CI 检查流水线 [.github/workflows/ci.yml](../.github/workflows/ci.yml)。
- 建立持久化任务管理台账（`TASKS.md`、`PROGRESS.md`、`BUGS.md`、`AGENT_STATUS.md`、`CHANGELOG.md`、`NEXT.md`、`RELEASE_CHECKLIST.md`）。
