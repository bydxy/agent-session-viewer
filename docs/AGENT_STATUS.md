# 多智能体调度与运行状态台账（Agent Status）

最大并发上限：**10 个 Codex 智能体**。所有并发写操作必须在独立 `git worktree` 或完全正交的 Write Scope 内运行。

---

## 1. 角色分工池

| 智能体编号 | 专长模块 | 当前状态 | 绑定分支 / Worktree | 当前任务 | 最近交付/检查 |
| --- | --- | --- | --- | --- | --- |
| `Gemini（主控）` | 架构、设计审核、任务调度、集成与最终验收 | `ACTIVE` | 主工作区（`main` `811b31b`） | 审查合并波次并持续推进任务 DAG | `T-204`、`T-303` 与 Tauri 骨架已合入 |
| `Codex 01` | Rust 核心引擎、公共数据结构、`discovery`、`agent-cli` | `IDLE` | 已归档 `main` (`eb22bc6`) | 待领取 `T-209`（`T-208` 合入后即发） | `T-203` 6/6 通过 |
| `Codex 02` | 会话日志解析、格式兼容、`fixtures/sanitized/` | `IDLE` | 已归档 `main` (`811b31b`) | 待后续兼容回归测试 | `T-204` 9/9 通过（全套 43/43） |
| `Codex 03` | SQLite、FTS5 全文索引、数据管理与性能 | `IDLE` | 已归档 `main` (`c02db91`) | 待领取 `T-403` | `T-205` 6/6 通过（含增量 FTS5） |
| `Codex 04` | 文件监听、异步任务、Tokio 事件总线 & 统计 | `ACTIVE` | `codex/w2-t208-watcher` (`.worktrees/t208`) | `T-208`（Tokio 监听与增量同步引擎） | `T-207` 6/6 通过 |
| `Codex 05` | Tauri 2 桌面端、IPC、窗口集成、Windows 打包 | `IDLE` | 主干骨架 `acb8f1e` 已就绪 | 待领取 `T-301`（`T-208` 合入即发） | Tauri 354 包编译通过 |
| `Codex 06` | 全局设计系统、Tokens、19 个 `packages/ui` 组件 | `IDLE` | 已归档 `main` (`dc05d6c`) | 待领取 `T-402` | `T-302` 9/9 通过 + 构建绿 |
| `Codex 07` | 会话管理、搜索、筛选、前端服务契约 | `ACTIVE` | `codex/w3-t304-sessions-search` (`.worktrees/t304`) | `T-304`（会话侧栏与全局/会话内 FTS5 搜索） | `T-303` 18/18 与构建全绿 |
| `Codex 08` | 2D 时间线、调用链、子智能体关系、Diff、3D 壳 | `ACTIVE` | `codex/w3-t305-timeline-agents` (`.worktrees/t305`) | `T-305`（2D 虚拟时间线、多智能体树、懒加载检查器） | `npm ci` 完成，TDD 开发中 |
| `Codex 09` | 脱敏导出、Token/性能统计、设置 | `ACTIVE` | `codex/w3-t306-analytics-export` (`.worktrees/t306`) | `T-306`（统计看板、设置与脱敏导出确认流） | `T-206` 6/6 通过；TDD 开发中 |
| `Codex 10` | 自动化测试、代码交叉审查、压测、质量保障 | `IDLE` | 只读 / 测试沙箱 | 待领取 `T-210` / `T-401` | Round 4 实测通过 |

---

## 2. 活跃 Worktree 清单

- `E:/ai/shishi/.worktrees/t208` -> `codex/w2-t208-watcher`（Codex 04 / `T-208`）
- `E:/ai/shishi/.worktrees/t304` -> `codex/w3-t304-sessions-search`（Codex 07 / `T-304`）
- `E:/ai/shishi/.worktrees/t305` -> `codex/w3-t305-timeline-agents`（Codex 08 / `T-305`）
- `E:/ai/shishi/.worktrees/t306` -> `codex/w3-t306-analytics-export`（Codex 09 / `T-306`）
