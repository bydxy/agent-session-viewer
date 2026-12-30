# 当前整体开发进度（Progress）

> 更新时间：阶段 2 进行中，`T-201` 已合入 `main`；`T-202`、`T-302` 收尾校验中，Wave 2B 模块骨架与 Rust 依赖锁定完成。

---

## 1. 总体进度统计

- **当前所处阶段**：阶段 2/3 并行推进（`T-203` 探测、`T-205` 增量索引、`T-206` 脱敏导出、`T-207` 统计与 `T-302` UI 组件库均已合入 `main`）
- **总任务数**：`24`（阶段 1: `1` / 阶段 2: `10` / 阶段 3-4: `7` / 阶段 5: `6`；当前：`8 Done / 2 InProgress / 14 TODO`）
- **已完成任务**：`8 / 24`（`33.3%`，完成 `T-101`、`T-201`、`T-202`、`T-203`、`T-205`、`T-206`、`T-207`、`T-302`）
- **正在进行**：`T-204`（流式 JSONL/Zstd 解析）、`T-303`（前端服务层与严格契约）

---

## 2. 分阶段里程碑看板

| 阶段 | 包含任务 | 已完成 | 进行中 | 待开发 | 阻塞 | 完成率 |
| --- | --- | --- | --- | --- | --- | --- |
| 阶段 1：规范与设计系统基线 | `T-101` | 1 | 0 | 0 | 0 | 100% |
| 阶段 2：`agent-core`、索引、监听与 CLI | `T-201` ~ `T-210` | 6 | 1 | 3 | 0 | 60% |
| 阶段 3/4：Tauri 2 桌面宿主与 2D/3D 前端 | `T-301` ~ `T-307` | 1 | 1 | 5 | 0 | 14% |
| 阶段 5：E2E/压测优化与正式发布 | `T-401` ~ `T-503` | 0 | 0 | 6 | 0 | 0% |

---

## 3. 已完成与最近里程碑验证摘要

- **阶段 1（`T-101`）**：完成 15+ 规范文档、`--asv-*` Tokens、19 个组件规格与安全/测试/多智能体协同机制；`npm run check`、`git diff --check` 与 Codex Round 4 `APPROVED`。
- **`T-201`**：完成 Rust Workspace 搭建与冻结公共数据结构（`model.rs`、`error.rs`、`SessionSourceAdapter`），`cargo fmt`/`clippy -D warnings`/`cargo test`（10/10）全通过并合入 `main`（`e0fbc9f`）。
- **`T-203`**：实现只读 `CODEX_HOME` 探测、优先级解析与源文件枚举（防符号链接与越界路径、读写前校验、错误透明暴露），通过 6/6 `discovery_tests`（全套 22/22）并合入 `main`（`eb22bc6`）。
- **`T-206`**：实现位置限定脱敏规则（工具入参 `signature`/`user_id` 永不豁免、UUID 标识保留与脱敏幂等、`codex_home` 防写拦截与原子临时重命名导出），通过 6/6 `redact_export_tests`（全套 34/34）合入 `main`（`a29f88e`）。
- **`T-205`**：实现物理隔离 SQLite WAL + 增量 FTS5（`content='', detail='none', contentless_delete=1`）可重建索引及局部 `seek(byte_offset)` 上下文回读，并通过 6/6 `index_tests`（全套 28/28）合入 `main`（`c02db91`）。
- **`T-207`**：实现真实统计聚合 `stats.rs`（严格区分 `None` 缺失 Token、纯整数 RFC3339 耗时计算、工具与模型统计），`16/16` 单测与静态检查全绿并合入 `main`（`d4a0b36`）。
- **`T-302`**：搭建前端 Monorepo 骨架（`package.json`、`tsconfig`、`eslint`、`vitest`、`apps/web`、`packages/ui`），完整落地 `--asv-*` Tokens（Light/Dark、`html.win`、`--asv-dpx`/`--asv-scrollbar-w`）及 19 个公共组件，静态守卫与单测 `9/9` 及 Vite 构建（75KB gzip JS）全绿并合入 `main`（`dc05d6c`）。
- **工具链状态**：`rustc 1.101.0`、`cargo 1.101.0`、`rustfmt`、`clippy`、`node v24.24.0`、`npm 11.10.1`、VS 18、已锁定并离线缓存 Wave 2B Rust 依赖（103 packages，含 `rusqlite` `bundled`、`zstd`、`tokio`、`notify`、`regex`、`clap`）。
