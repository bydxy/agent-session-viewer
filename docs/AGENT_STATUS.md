# 多智能体调度与运行状态台账（Agent Status）

最大并发上限：**10 个 Codex 智能体**。所有并发写操作必须在独立 `git worktree` 或完全正交的 Write Scope 内运行。

---

## 1. 角色分工池

| 智能体编号 | 专长模块 | 当前状态 | 绑定分支 / Worktree | 当前任务 | 最近交付/检查 |
| --- | --- | --- | --- | --- | --- |
| `Gemini（主控）` | 架构、设计审核、任务调度、集成与最终验收 | `ACTIVE` | 主工作区（`main`） | 提交阶段 1 基线并派发 Wave 2A | 阶段 1 已验收 |
| `Codex 01` | Rust 核心引擎、公共数据结构、`discovery`、`agent-cli` | `ACTIVE` | `codex/w2-t203-discovery` (`.worktrees/t203`) | `T-203`（`CODEX_HOME` 只读探测与枚举） | `gpt-6.3-astra` 执行中 |
| `Codex 02` | 会话日志解析、格式兼容、`fixtures/sanitized/` | `ACTIVE` | `codex/w2-t204-parser` (`.worktrees/t204`) | `T-204`（版本化流式 JSONL / Zstd 解析与兼容降级） | `T-202` 已合入 `main`（`35378a7`） |
| `Codex 03` | SQLite、FTS5 全文索引、数据管理与性能 | `ACTIVE` | `codex/w2-t205-sqlite-fts5` (`.worktrees/t205`) | `T-205`（SQLite+FTS5 可重建索引引擎） | `gpt-6.3-astra` 执行中 |
| `Codex 04` | 文件监听、异步任务、Tokio 事件总线 & 统计 | `ACTIVE` | `codex/w2-t207-stats` (`.worktrees/t207`) | `T-207`（真实统计聚合 `stats.rs`） | `gpt-6.3-astra` 执行中 |
| `Codex 05` | Tauri 2 桌面端、IPC、窗口集成、Windows 打包 | `IDLE` | 待分配 | 待领取 `T-301` | - |
| `Codex 06` | 全局设计系统、Tokens、19 个 `packages/ui` 组件 | `ACTIVE` | `codex/w3-t302-ui-tokens-kit` (`.worktrees/t302`) | `T-302`（`--asv-*` Tokens 与 19 个公共组件库） | `gpt-6.3-astra` 执行中 |
| `Codex 07` | 会话管理、搜索、筛选、前端服务契约 | `IDLE` | 待分配 | 待领取 `T-303` / `T-304` | - |
| `Codex 08` | 2D 时间线、调用链、子智能体关系、Diff、3D 壳 | `IDLE` | 待分配 | 待领取 `T-305` | - |
| `Codex 09` | 脱敏导出、Token/性能统计、设置 | `ACTIVE` | `codex/w2-t206-redact-export` (`.worktrees/t206`) | `T-206`（脱敏引擎与 JSON/MD 导出） | `gpt-6.3-astra` 执行中 |
| `Codex 10` | 自动化测试、代码交叉审查、压测、质量保障 | `IDLE` | 只读 / 测试沙箱 | 阶段 1 交叉审查已通过（`APPROVED`） | Round 4 实测通过 |

---

## 2. 活跃 Worktree 清单

- `E:/ai/shishi/.worktrees/t203` -> `codex/w2-t203-discovery`（Codex 01 / `T-203`）
- `E:/ai/shishi/.worktrees/t204` -> `codex/w2-t204-parser`（Codex 02 / `T-204`）
- `E:/ai/shishi/.worktrees/t205` -> `codex/w2-t205-sqlite-fts5`（Codex 03 / `T-205`）
- `E:/ai/shishi/.worktrees/t206` -> `codex/w2-t206-redact-export`（Codex 09 / `T-206`）
- `E:/ai/shishi/.worktrees/t207` -> `codex/w2-t207-stats`（Codex 04 / `T-207`）
- `E:/ai/shishi/.worktrees/t302` -> `codex/w3-t302-ui-tokens-kit`（Codex 06 / `T-302`）
