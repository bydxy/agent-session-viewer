# 持久化开发任务清单（Tasks）

状态约定：`TODO`（待开发） | `IN_PROGRESS`（正在开发） | `REVIEW`（等待审查） | `TESTING`（正在测试） | `BLOCKED`（存在阻塞） | `DONE`（已通过验收）

---

## 阶段 1 — 规范基线（已完成）

| 任务编号 | 任务名称 | 优先级 | 依赖关系 | 负责智能体 | 当前状态 | 修改文件 | 验收条件 | 测试结果 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `T-101` | 架构、Design System、安全/测试/多智能体规范基线建设 | P0 | - | Gemini + Codex | `DONE` | `AGENTS.md`, `GEMINI.md`, `docs/*`, `scripts/check-repository.mjs` | 15+ 规范文档一致性校验通过，无遗漏与冲突 | `npm run check` exit 0；`git diff --check` exit 0；Codex Round 4 `APPROVED` |

---

## 阶段 2 — `agent-core` 核心底座与 CLI（Wave 2A / 2B / 2C）

| 任务编号 | 任务名称 | 优先级 | 依赖关系 | 负责智能体 | 当前状态 | 修改文件 | 验收条件 | 测试结果 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `T-201` | Rust Workspace 与冻结核心公共数据结构（`model.rs`） | P0 | `T-101` | Codex 01 | `DONE` | `Cargo.toml`, `crates/agent-core/Cargo.toml`, `crates/agent-core/src/lib.rs`, `crates/agent-core/src/model.rs`, `crates/agent-core/src/error.rs`, `crates/agent-cli/Cargo.toml` | 定义 `CanonicalEvent`（含 `extensions`/`raw`/`data`）、`SourceLocation`、`CompatibilityStatus`、`EventStatus`、`SessionSourceAdapter`、`CoreError` 及单测；无生产 `.unwrap()` | Merged `e0fbc9f`；`cargo fmt`、`clippy -D warnings`、`cargo test` (10/10)、`npm run check` 全绿 |
| `T-202` | 脱敏 Codex 测试样例集与压测生成工具（`fixtures/sanitized/`） | P0 | `T-201` | Codex 02 | `DONE` | `fixtures/sanitized/**`（13 个文件） | 覆盖正常会话、工具调用、子智能体、Zstd 压缩、半行、`parse_error`、未知 `payload.type`、假密钥、`session_index.jsonl` 及确定性 10k/100k 生成脚本 | Merged `35378a7`；`verify_fixtures.py`、1k/10k Zstd 压测与 `npm run check` 全绿 |
| `T-203` | `CODEX_HOME` 只读探测与文件枚举（`discovery.rs`） | P0 | `T-201` | Codex 01 | `DONE` | `crates/agent-core/src/discovery.rs`, `crates/agent-core/tests/discovery_tests.rs` | 支持环境变量与 `~/.codex` 回退；隔离 `TempDir` 测试；绝不写源文件；权限错误不伪装空列表 | Merged `eb22bc6`；`cargo fmt`/`clippy`/`test`（6/6 discovery + 全套 22/22）全绿 |
| `T-204` | 版本化流式 JSONL / Zstd 解析与兼容降级（`parser/`） | P0 | `T-201, T-202` | Codex 02 | `DONE` | `crates/agent-core/src/parser/**`, `crates/agent-core/tests/parser_tests.rs` | 支持 `.jsonl`/`.jsonl.zst`、单行损坏发出 `parse_error`、未知字段进 `extensions`、子智能体/工具链/耗时/Token 解析 | Merged `811b31b`；`cargo fmt`/`clippy`/`test`（9/9 parser + 全套 43/43）与 `npm run check` 全绿 |
| `T-205` | 物理隔离 SQLite + FTS5 可重建索引引擎（`index/`） | P0 | `T-201` | Codex 03 | `DONE` | `crates/agent-core/src/index/mod.rs`, `crates/agent-core/tests/index_tests.rs` | WAL 模式 + `events_fts(content='', detail='none')` + `file_state` 字节偏移增量 + 局部回读上下文 + 增量 FTS5 + 一键删库重建 | Merged `c02db91`；`cargo fmt`/`clippy`/`test`（6/6 index + 全套 28/28）全绿 |
| `T-206` | 协议位置限定脱敏引擎与 JSON/Markdown 导出（`redact.rs`, `export.rs`） | P0 | `T-201` | Codex 09 | `DONE` | `crates/agent-core/src/redact.rs`, `crates/agent-core/src/export.rs`, `crates/agent-core/tests/redact_export_tests.rs` | 工具入参藏匿密钥不可豁免；路径/Git 远端/账号/Secret 掩码；UUID 会话标识保留；`preview_export` 与原子安全落盘 | Merged `a29f88e`；`cargo fmt`/`clippy`/`test`（6/6 redact+export + 全套 34/34）全绿 |
| `T-207` | 真实统计聚合（Token/模型/工具/耗时/错误，`stats.rs`） | P1 | `T-201` | Codex 04 | `DONE` | `crates/agent-core/src/stats.rs`, `crates/agent-core/tests/stats_tests.rs` | 全程消费真实规范事件与索引聚合，缺失字段明确标未知，禁止伪造数值 | Merged `d4a0b36`；`cargo fmt`/`clippy`/`test`（16/16）与 `npm run check` 全绿 |
| `T-208` | Tokio 文件监听、增量追尾与有界事件总线（`watcher.rs`） | P0 | `T-203, T-204, T-205` | Codex 04 | `DONE` | `crates/agent-core/src/watcher.rs`, `crates/agent-core/tests/watcher_tests.rs` | 防抖 + 半行缓冲 + 截断/轮转重建 + `byte_offset` 续读 `< 10ms` + 有界 MPSC 批处理 + 优雅停机 | Merged `0b5530a`；`cargo clippy -p agent-core -D warnings`、48/48 单元测试/集成测试（含 4/4 watcher 与 `TempDir` 隔离）与 `npm run check` 全绿 |
| `T-209` | `agent-cli` 命令行与显式本地 Web 只读服务 | P1 | `T-203..T-208` | Codex 01 + Gemini | `DONE` | `crates/agent-cli/src/**`, `crates/agent-cli/tests/cli_tests.rs` | `scan`/`search`/`export`/`doctor`/`rebuild-index`/`stats` 与 `--serve`（仅绑 `127.0.0.1` + 同源校验） | 已合入 `main`；补全 `.js`/`.css` MIME、规范化路径防穿越与冷启动兼容；`cargo clippy -D warnings`、55/55 工作区 Rust 测试与 `npm run check` 全绿 |
| `T-210` | 阶段 2 Rust 全量集成、只读防写守卫与 10k/100k 压测 | P0 | `T-201..T-209` | Codex 10 + Gemini | `DONE` | `tests/rust/**`, `crates/agent-cli/tests/integration_guard_tests.rs`, `crates/agent-core/src/redact.rs` | `cargo fmt/clippy -D warnings/test` 全绿、源文件 SHA-256 零变化、跨层 IPC 契约一致、工具字符串化 JSON 脱敏闭环 | Commit `6ba5831`；Rust 63/63、`verify-contracts.mjs`、10k/100k 压测 runner 通过 |

---

## 阶段 3 / 4 — Tauri 2 桌面宿主、Design System 组件库与全功能前端

| 任务编号 | 任务名称 | 优先级 | 依赖关系 | 负责智能体 | 当前状态 | 修改文件 | 验收条件 | 测试结果 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `T-301` | `apps/desktop`（Tauri 2 薄宿主、窗口管理、Capabilities 与 IPC） | P0 | `T-208` | Codex 05 + Gemini | `DONE` | `apps/desktop/src-tauri/src/**`, `apps/desktop/src-tauri/tests/desktop_ipc_tests.rs` | 单实例锁、WorkArea 校验窗口恢复、`1280×820`/`720×520` 缩放约束、自定义 Windows 标题栏按钮、最小权限 CSP、全套 IPC & `archive://updated` | 已合入 `main`；全部阻塞查询升级 `async fn` + `spawn_blocking`、最小化几何防护与 `tracing` 初始化；`cargo clippy -D warnings` 与 4/4 `desktop_ipc_tests` 全绿 |
| `T-302` | `packages/ui` 前端骨架、`--asv-*` Tokens 与 19 个公共组件 | P0 | `T-101` | Codex 06 | `DONE` | `package.json`, `tsconfig.json`, `eslint.config.mjs`, `packages/ui/**`, `apps/web/**` | 严格消费 `--asv-*`、Light/Dark 单帧切换、`--asv-dpx`/`--asv-scrollbar-w`、禁渐变/blur/左竖条/原生 select、19 个组件含单测 | Merged `dc05d6c`；`tsc`/`eslint --max-warnings 0`/`vitest`（9/9）/`vite build`/`npm run check` 全绿 |
| `T-303` | 前端类型契约、双端服务适配与全局状态/快捷键层 | P0 | `T-301, T-302` | Codex 07 | `DONE` | `apps/web/src/types/**`, `apps/web/src/services/**`, `apps/web/src/hooks/**`, `apps/web/src/tests/**` | `CanonicalEvent`/IPC 1:1 严格 TS 类型（无 `any`）、请求序号/Abort 防竞态、全局快捷键、应用设置持久化 | Merged `f54b7d8`；`tsc`/`eslint`/`vitest`（18/18）/`vite build`/`npm run check` 全绿 |
| `T-304` | 会话管理、全局与会话内 FTS5 检索与多条件筛选视图 | P0 | `T-302, T-303` | Codex 07 | `DONE` | `apps/web/src/features/sessions/**`, `apps/web/src/features/search/**`, `apps/web/src/tests/sessions-search.test.tsx` | 虚拟化 `Sidebar`、活跃/错误/只读状态、全局与会话内检索偏移高亮跳转、`CODEX_HOME` 选择与空态/错误态 | Merged `5cd7172`；`tsc`/`eslint`/`vitest`（30/30）/`vite build`/`npm run check` 全绿 |
| `T-305` | 2D 时间线、多智能体调用链、工具耗时与 Diff/Code/Raw 检查器 | P0 | `T-302, T-303` | Codex 08 | `DONE` | `apps/web/src/features/timeline/**`, `apps/web/src/features/agents/**`, `apps/web/src/features/inspector/**`, `apps/web/src/tests/timeline-inspector.test.tsx` | `TanStack Virtual` 万级/十万级 2D 时间线、Follow Tail 防跳动、错误重试跳转、子智能体树与关系图、按需拉取 `raw` JSON 与 Diff 对比 | Merged `f74ee08`；动态行高测量 + 检查器事件切换重置修复；`vitest`（22/22）与全门禁通过 |
| `T-306` | 数据统计仪表盘、设置面板与脱敏导出预览工作流 | P1 | `T-302, T-303` | Codex 09 | `DONE` | `apps/web/src/features/analytics/**`, `apps/web/src/features/settings/**`, `apps/web/src/features/export/**`, `apps/web/src/tests/analytics-export.test.tsx` | Token/模型/工具/耗时/错误统计、文件变更分析、主题/字号/减动效设置、导出脱敏预览弹窗与用户显式写入 | Merged `57fe785`；`vitest`（25/25）与全门禁通过 |
| `T-307` | 二维流程与调用链可视化及组件画廊 | P1 | `T-305` | Gemini + 并行会话 | `DONE` | `apps/web/src/features/visualizations/**`, `apps/web/src/features/gallery/**`, `apps/web/src/App.tsx`, `apps/web/src/i18n/index.ts`, `docs/VISUALIZATIONS.md` | 基于真实事件生成二维流程、泳道、瀑布、文件变更与活跃度视图，保留未知时间跨度并支持中英切换 | `visualizations.test.ts` + `visualizations-ui.test.tsx` + `tsc`/`lint`/`build` 全绿 |

---

## 阶段 5 — 自动化保障、实机视觉打磨、压测优化与正式发布

| 任务编号 | 任务名称 | 优先级 | 依赖关系 | 负责智能体 | 当前状态 | 修改文件 | 验收条件 | 测试结果 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `T-401` | 前端单测、跨层守卫、Playwright E2E 与多主题多分辨率视觉回归 | P0 | `T-301..T-306` | Gemini | `DONE` | `playwright.config.ts`, `tests/e2e/**`, `apps/web/public/favicon.png` | `tsc --noEmit`、ESLint、Vitest、IPC 契约守卫、Playwright Light/Dark & `1280×820`/`720×520`/`760×540` 全绿 | Commit `a6adadb` + 4/4 Playwright（含 Live SSE/Ctrl+K）全绿 |
| `T-402` | 实机启动桌面/Web 应用逐页 UI/UX 审查与多轮视觉调优 | P0 | `T-401` | Gemini | `DONE` | `apps/desktop/src-tauri/src/lib.rs`, `apps/web/src/**`, `packages/ui/src/**`, `crates/agent-core/src/index/mod.rs` | 真实运行 Tauri 桌面端与截图复核所有 UI 细节清单并修完所有视觉瑕疵 | Commit `1565a64`；修复统计请求风暴、时间线排序、KnownFolders 回退、Maximize 图标、Sidebar 标题栏与初始滚动；实机 `1942×1286` HiDPI 截屏验收通过 |
| `T-403` | 10k / 100k 大规模性能压测（启动/内存/CPU/滚动/搜索）与深度优化 | P0 | `T-401` | Gemini | `DONE` | `crates/agent-core/src/{parser/mod.rs,index/mod.rs,watcher.rs}`, `crates/agent-cli/src/lib.rs`, `apps/desktop/src-tauri/src/backend.rs`, `docs/PERFORMANCE.md` | 真实实测满足并优于基线（TTI `<600ms`、RSS `<150MB`、搜索 `<150ms`、60fps），记录优化前后实测对比 | Commit `16badbc`；100k Peak RSS 从 `790.91 MB` 降至 `20.88 MB`（降幅 37.9x）；50k `20.73 MB`；TTI `361 ms`；FTS `20.3 ms`；10k 滚动 `148 fps` |
| `T-501` | 代码/依赖清理、CI/CD 完善与全套正式文档/更新日志定稿 | P0 | `T-402, T-403` | Gemini | `DONE` | `.github/workflows/**`, `README*.md`, `docs/**` | 无冗余代码/依赖；CI 覆盖全量门禁；安装使用文档完整；全套回归测试零失败 | `unused-crate-dependencies` 零告警；`ci.yml` + `release.yml` 落地；中英 `README` 与全套 `docs/*` 同步 |
| `T-502` | Windows Release 构建、`exe`/安装包生成及实机安装运行卸载验证 | P0 | `T-501` | Gemini | `DONE` | `target/release/agent-desktop.exe`, `target/release/bundle/{nsis,msi}/` | `npx tauri build` 成功，生成安装包与可执行文件，并在本机实测安装/启动/脱敏加载/导出/卸载 | NSIS (`3.64 MiB`) + MSI (`5.26 MiB`) + `.exe` (`14.42 MiB`) 生成；静默安装 `0`、冷启动加载 `7` 会话/`53` 事件、SHA-256 源只读 `8/8`、静默卸载与注册表清理全部通过 |
| `T-503` | GitHub 仓库最终同步、Release 创建与发布产物校验 | P0 | `T-502` | Gemini | `DONE` | Git Tag, GitHub Release `v0.1.0`, `docs/RELEASE_CHECKLIST.md` | 验证远程发布页与安装包下载可用，[RELEASE_CHECKLIST.md](./RELEASE_CHECKLIST.md) 全部勾选闭环 | 已推送 `main` 并发布 `v0.1.0` Release（NSIS/MSI/`agent-desktop.exe`/`agent-cli` 4 份产物上传完毕），下载 `agent-cli-windows-x86_64.zip` 校验 SHA-256 `98E8A46F...F30C` 一致 |
| `T-504` | `v0.1.1` GB 级归档秒开后台流式索引、EN/ZH-CN 切换与 CI 修复 | P0 | `T-503` | Gemini | `DONE` | `crates/agent-core/src/{redact.rs,watcher.rs,index/mod.rs}`, `apps/desktop/src-tauri/**`, `apps/web/src/**`, `.github/workflows/ci.yml`, `tests/e2e/workbench.spec.ts` | 桌面窗口 `< 300ms` 秒开、811 文件/1.91GB 后台流式索引不抢锁、`EN`/`简体中文` 默认英文切换、全门禁与双平台 CI 绿灯及 `v0.1.1` 安装包/Release 验证 | 全套 Rust (67 tests) / Vitest (37 tests) / Playwright (5/5 含双语/10k) 全绿；811 文件 / 1.914 GB 实测窗口 `167 ms` 秒开、NSIS `0.1.1` 静默装卸通过 |
| `T-505` | 发布前 Codex 6.3 独立审查整改（第 1–7 轮全部安全、并发、UI、数据卫生与测试修复及全量复测） | P0 | `T-504` | Gemini + Codex (`gpt-6.3-astra`) | `TESTING` | `crates/agent-core/src/**`, `crates/agent-cli/src/lib.rs`, `apps/desktop/src-tauri/src/backend.rs`, `apps/web/src/**`, `packages/ui/src/**`, `docs/**` | 完成 Codex 1–7 轮全部代码、UI、数据卫生与测试整改并实机复测，经 Codex 第 8 轮复核 `APPROVED` 后发布 `v0.1.2` | Debug+Release Rust `94/94`、Clippy 0 告警、Vitest `51/51`（14 文件）、`vite build` 按需分包 `391.17 kB`、Playwright `5/5`（TTI `248 ms` / FTS `17.9 ms` / `157.9 fps` / `truncatedTabs === []`）、`0.1.2` NSIS（`3.69 MiB`）/ MSI（`5.34 MiB`）装卸通过、`1.914 GB` 窗口 `205 ms` 秒开 / GUI 退出 `236 ms` / 核心中止 `4.78 ms`；待提交 Codex 第 8 轮终审 |
