# 当前整体开发进度（Progress）

> 更新时间：`T-209`（`agent-cli`）与 `T-301`（Tauri 2 桌面宿主）均已完成复审加固并合入 `main`，Rust 工作区 55/55 全绿、Frontend 35/35 全绿、Zero Clippy Warnings；阶段 3/4 前端与桌面宿主 100% 完成，立即进入 `T-210` 全链路集成压测与阶段 5 实机测试与正式发布。

---

## 1. 总体进度统计

- **当前所处阶段**：阶段 2/5 衔接（核心与桌面全量合流，启动 `T-210` 与 Playwright/实机调优/Windows 打包）
- **总任务数**：`24`（阶段 1: `1` / 阶段 2: `10` / 阶段 3-4: `7` / 阶段 5: `6`；当前：`17 Done / 1 InProgress / 6 TODO`）
- **已完成任务**：`17 / 24`（`70.8%`，完成 `T-101`、`T-201`~`T-209`、`T-301`~`T-307`）
- **正在进行**：`T-210`（全工作区只读防写守卫、IPC 契约交叉校验与 10k/100k 初始压测）

---

## 2. 分阶段里程碑看板

| 阶段 | 包含任务 | 已完成 | 进行中 | 待开发 | 阻塞 | 完成率 |
| --- | --- | --- | --- | --- | --- | --- |
| 阶段 1：规范与设计系统基线 | `T-101` | 1 | 0 | 0 | 0 | 100% |
| 阶段 2：`agent-core`、索引、监听与 CLI | `T-201` ~ `T-210` | 9 | 1 | 0 | 0 | 90.0% |
| 阶段 3/4：Tauri 2 桌面宿主与 2D/3D 前端 | `T-301` ~ `T-307` | 7 | 0 | 0 | 0 | 100.0% |
| 阶段 5：E2E/压测优化与正式发布 | `T-401` ~ `T-503` | 0 | 0 | 6 | 0 | 0% |

---

## 3. 已完成与最近里程碑验证摘要

- **`T-301`（`apps/desktop` Tauri 2 桌面宿主）**：落地 `DesktopBackend` 与全部 13 个 `#[tauri::command(rename_all = "snake_case")]` 异步 `spawn_blocking` 接口、`archive://updated` 事件桥、单实例锁定、WorkArea 窗口恢复（过滤 Windows 最小化异常坐标）、Windows 无边框自定义标题栏控制、`window_min(z)` 缩放约束与安全 URL/目录打开；`cargo clippy --workspace --all-targets --offline -- -D warnings` 零告警，`desktop_ipc_tests` 4/4（工作区总计 55/55）全绿。
- **`T-209`（`crates/agent-cli`）**：实现 `scan`/`search`/`stats`/`export`/`rebuild-index`/`doctor`/`serve`（仅绑 `127.0.0.1` + `Host`/`Origin` DNS Rebinding 防护 + SSE + 静态资源 MIME 精确映射与 `Component::Normal`/Canonical 路径防穿越）；`cli_tests` 3/3 全绿。
- **`T-307` & 主工作台 `App.tsx`（`4e82eb4`）**：打通三栏自适应桌面布局（`1120px`/`960px` 断点、拖拽分栏、Windows 自定义 44px 标题栏控制、全局快捷键、显式“Local backend required”非伪造冷启屏），并以 `@asv/ui/timeline3d` 动态分包合入 `3D` 视图（`dist/assets/timeline3d-*.js` 8.52 kB 独立加载，无 WebGL 自动回退 2D）；`tsc --noEmit`、`eslint`、`vitest run`（35/35）与 `npm run check` 全绿。
- **`T-208`（`0b5530a`）**：实现 Tokio 防抖监听与增量追尾引擎（半行缓冲、截断/轮转探测、有序批处理与停机协调）；隔离 `db_dir` 外部目录校验，Rust Core 全部 `48/48` 测试与 `clippy -D warnings` 全绿。
- **FTS5 `detail=none` 根因修复（`028ed41`）**：修复无内容表 `detail='none'` 在含下划线/连字符查询词时触发 `"fts5: phrase queries are not supported"` 错误，统一按词法切片并显式 `" AND "` 引号连接。
- **`T-204`（`811b31b`）**：实现流式 JSONL/Zstd 解析器（8MB 单行保护、唯一工具输出事件 ID 消除 SQLite 主键冲突、顶层 `timestamp` 与 `token_count.info` 变体支持、增量恢复保真 `session_id`、半行缓冲与 `parse_error` 降级）；全套 `agent-core` 43/43 测试与 `cargo fmt`、`npm run check` 全绿。
- **`T-303`（`f54b7d8`）**：完成 1:1 严格 TypeScript 领域模型、Tauri 2（含原生 `transformCallback` + `plugin:event|listen` 回退）/ HTTP SSE / 内存三端适配、`RequestSequencer` 防竞态与全局快捷键/偏好设置 Hook；`tsc --noEmit`、`eslint`、`vitest run`（18/18）、`vite build` 与 `npm run check` 全绿。
- **Tauri 2 桌面骨架（`acb8f1e`）**：初始化 `apps/desktop/src-tauri` 图标/配置/Capabilities，离线锁定 Tauri 2 全部 354 个依赖包并编译验证通过。
- **`T-201`**：完成 Rust Workspace 搭建与冻结公共数据结构（`model.rs`、`error.rs`、`SessionSourceAdapter`），`cargo fmt`/`clippy -D warnings`/`cargo test`（10/10）全通过并合入 `main`（`e0fbc9f`）。
- **`T-203`**：实现只读 `CODEX_HOME` 探测、优先级解析与源文件枚举（防符号链接与越界路径、读写前校验、错误透明暴露），通过 6/6 `discovery_tests`（全套 22/22）并合入 `main`（`eb22bc6`）。
- **`T-206`**：实现位置限定脱敏规则（工具入参 `signature`/`user_id` 永不豁免、UUID 标识保留与脱敏幂等、`codex_home` 防写拦截与原子临时重命名导出），通过 6/6 `redact_export_tests`（全套 34/34）合入 `main`（`a29f88e`）。
- **`T-205`**：实现物理隔离 SQLite WAL + 增量 FTS5（`content='', detail='none', contentless_delete=1`）可重建索引及局部 `seek(byte_offset)` 上下文回读，并通过 6/6 `index_tests`（全套 28/28）合入 `main`（`c02db91`）。
- **`T-207`**：实现真实统计聚合 `stats.rs`（严格区分 `None` 缺失 Token、纯整数 RFC3339 耗时计算、工具与模型统计），`16/16` 单测与静态检查全绿并合入 `main`（`d4a0b36`）。
- **`T-302`**：搭建前端 Monorepo 骨架（`package.json`、`tsconfig`、`eslint`、`vitest`、`apps/web`、`packages/ui`），完整落地 `--asv-*` Tokens（Light/Dark、`html.win`、`--asv-dpx`/`--asv-scrollbar-w`）及 19 个公共组件，静态守卫与单测 `9/9` 及 Vite 构建（75KB gzip JS）全绿并合入 `main`（`dc05d6c`）。
- **工具链状态**：`rustc 1.101.0`、`cargo 1.101.0`、`rustfmt`、`clippy`、`node v24.24.0`、`npm 11.10.1`、VS 18、已锁定并离线缓存 Wave 2B Rust 依赖（103 packages，含 `rusqlite` `bundled`、`zstd`、`tokio`、`notify`、`regex`、`clap`）。
