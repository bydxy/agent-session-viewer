# 功能变更记录（Changelog）

遵循 Keep a Changelog 规范记录每个里程碑与重要交付，所有条目的兼容性和性能数字均以实测为依据。

---

## [0.1.2] - 2026-12-31

### Added & Changed
- 确定纯二维（2D）极简工作台为唯一主视图（同步收敛规范与 UI 包）；新增 `archived_sessions` 归档扫描支持、`AppDiagnostics.source`（`SourceDiagnostics`）设置页诊断面板、基于脱敏工作目录的项目树筛选（[projectGrouping.ts](../apps/web/src/features/sessions/projectGrouping.ts)），以及 `Flow` / `Swimlanes` / `Waterfall` / `File Changes` / `Activity` 五个二维衍生视图与交互式 `ComponentGallery`（完整支持 `EN` / `简体中文` 切换）。
- 将前端工具栏 9 个视图 Tab 调整为自然列宽（`max-content`）并在 `< 1220px` 紧凑断点折行展示，消除 `1280×820`、`1942×1286` 与 `720×520` 视口下的标题/Tab 字符截断与按钮挤压；完善 Playwright `truncatedTabs === []` 零截断自动守卫。

### Security & Reliability
- `T-505`（发布前 Codex 6.3 第 1–4 轮交叉审查全部修复）：
  - 引入 [discovery.rs](../crates/agent-core/src/discovery.rs) 统一 `open_confined_regular_file` 与 `ensure_outside_codex_home`（严格解析最长现存非符号链接祖先，拒绝坏符号链接与越界导出/索引路径）；[export.rs](../crates/agent-core/src/export.rs) 使用原子 `.tmp` 独占创建（`create_new(true)`）与安全 `Redactor::redact_subagent_link`。
  - 加固 [redact.rs](../crates/agent-core/src/redact.rs)：修复 `redact_envelope_id` 与 `session_meta.id` 对前缀+UUID / 32 位十六进制字符串及非 UUID 标识的绕过；修复相对 `source.file` 路径中内嵌邮箱/账号/Secret 的漏脱敏；内置无外部依赖 pure-Rust `sha256_hex` 与统一 `redact_detail_page`、`cap_json_preview`。
  - 将 `SCHEMA_VERSION` 升级至 `"6"`，在 [parser/mod.rs](../crates/agent-core/src/parser/mod.rs) 内联同流计算 `.jsonl` 与 `.jsonl.zst`（`SharedFileDigest` 原生压缩字节域）全前缀 128 位 `PrefixDigest` 并在事务提交前与源绑定一致；在 [watcher.rs](../crates/agent-core/src/watcher.rs) 对 `updated_session_ids` 执行脱敏并通过可取消通道投递终态 `idle` 批处理。
  - 在 [index/mod.rs](../crates/agent-core/src/index/mod.rs)、[backend.rs](../apps/desktop/src-tauri/src/backend.rs) 与 [agent-cli](../crates/agent-cli/src/lib.rs) 中落地单一 SQL 原子 `get_event_raw_for_session` 归属检查与 `search_events_paged` 真分页（突破 200 条截取限制）；移除 `PooledStore` `Deref::expect`（改用短锁 `ReadConnPool` `.get()`/`get_mut()` 返回 `Result`）；导出确认票据切换 `sha256_hex`；修复 `watcher.shutdown().await` 失败时提前返回导致的 `relay.abort()` 漏调。
  - 前端修复 [EventInspectorPanel.tsx](../apps/web/src/features/inspector/EventInspectorPanel.tsx) 因 `loadingRaw` 依赖导致的异步懒加载自取消竞态、`payload` 标签页补充 `sanitizeJsonValue`，以及 [TimelineWorkspace.tsx](../apps/web/src/features/timeline/TimelineWorkspace.tsx) 行内 `Raw JSON` 错误提示与重试恢复（配合 `App.tsx` `useCallback` 稳定引用）。
  - `T-505`（Round 5–6 深入收口与 Codex 第 6 轮整改）：
    - Round 5：Zstd trailer 错误透传；`agent-cli` 与 Desktop `ReadConnPool`/worker 统一只读 `IndexStore::open_read_only` + HTTP 重建生命周期锁与预览票据校验；SSE 先订阅后读快照；`open_confined_regular_file` 检查原始路径段 symlink；`redact_path_display` 覆盖相对路径 UUID；前端 `Flow` 边、`Waterfall` 无 `0 ms`、`Activity` 日期校验与事件跳转、`React.lazy` 按需分包、`advanced.tsx`/画廊/项目树全量双语及 `rawLoaded` 区分合法 `null`。
    - Round 6–7：`DbWriteActor::run` 与 `shutdown()` 原子入队并发闭环并用真实 SQLite 持久化复核；`.jsonl.zst` 解析前先 `O(1)` 内存完整校验防跨分块半提交；`redact_path_display`/`is_safe_source_file`/`discovery::format_warning`/`safe_path_display`/`tracing::warn!`/`source_diagnostics` 全链路消除路径/UUID/令牌泄漏；`list_sessions_paged`/`get_session_detail`/`search_events_paged` 事务化 WAL 快照；Desktop watcher relay 切换 OS 线程 `blocking_recv()` 在全运行时（含 `CurrentThread`）确定性 join；前端 `DETAIL_PAGE_LIMIT = 500`、可视化状态双编码、`zh-CN` `vizActivityDesc` 本地化、`FileTree` `--asv-space-4`、`ComponentGallery` 覆盖渲染全部 `C043, C059-C100` 组件，并清除真实环境扫描报告与文档会话 UUID。
    - 最新实测（`v0.1.2`）：Debug+Release Rust `94/94` 全绿、Clippy 0 告警、Vitest `14 文件 / 51 测试` 全绿、`vite build` 主包 `391.17 kB` + 按需视图分包、Playwright `5/5`（TTI `248 ms` / FTS `17.9 ms` / `157.9 fps` / `truncatedTabs === []`）、CLI `10k`/`100k`（100k 峰值 `44.11 MB`）、`0.1.2` NSIS（`3.69 MiB`）/ MSI（`5.34 MiB`）静默装卸全通、`811` 文件 / `1.914 GB` 原生窗口 `205 ms` 秒开 / 桌面退出 `236 ms` / 核心中止 `4.78 ms`（`5/5` 源 SHA-256 零修改）。

---

## [0.1.1] - 2026-12-31

### Added
- `T-504`：新增界面双语切换系统（[i18n/index.ts](../apps/web/src/i18n/index.ts)），默认 `English`（`en`），支持工具栏快捷按钮（`EN`/`中文`）与设置面板自定义 `Select` 切换为 `简体中文`（`zh-CN`）并持久化；补充双语紧凑宽度（`1280×820`、`720×520`）Playwright 自动化与截图回归。
- 新增 `sync_codex_home_streaming` 后台流式索引与 `Redactor::shared()` 全局缓存，按最新修改时间优先增量写入并实时推送 `archive://updated`（含 `indexing_in_progress` 状态标记）。
- 新增 `--release` 大容量基准工具 [bench_desktop_191gb.rs](../apps/desktop/src-tauri/examples/bench_desktop_191gb.rs)，实测 `811` 文件 / `1.914 GB` 模拟归档：桌面窗口 `167 ms` 秒开、首批会话 `125.66–129.46 ms` 可见、后台建库期并发查询延迟 `< 80 ms`、关闭窗口 `108 ms` 干净退出。

### Fixed
- 修复 `DesktopBackend::new()` 与 `ArchiveWatcher::start()` 启动阶段同步阻塞问题，改为独立 WAL 读写连接（`write_lock`）+ `ShutdownToken` 细粒度取消；修复 `list_sessions` 与 `event_raw` 全表扫描（改用 SQL `count_sessions` 与 `event_belongs_to_session`）及单条超长 JSON 预览限流（默认 120 条/页、单字符串预览上限 `16,384` 字符）。
- 修复倒序增量索引下 `subagents` 表出现重复子会话记录、修复 `useI18n()` 引用不稳导致导出预览对话框输入时重置预览、统一英文界面显式使用 `en-US` 日期格式。
- 修复云端 CI 中 9 个前端源文件末尾空行及 Windows Job 缺少 `npx playwright install chromium` 问题（[.github/workflows/ci.yml](../.github/workflows/ci.yml)）。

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
- `T-307`：旧版空间渲染模块已移除，主工作台统一采用二维时间线与分析视图。
- 主工作台集成（`App.tsx`）：接入三栏自适应布局、`960px`/`1120px` 抽屉/停靠响应、Windows 44px 无边框窗口控制、快捷键与非伪造冷启状态页，并打通 `Timeline` / `Agents` / `Analytics` 三个核心视图。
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
