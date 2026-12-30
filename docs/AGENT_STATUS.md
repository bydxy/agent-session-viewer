# 多智能体调度与运行状态台账（Agent Status）

最大并发上限：**10 个 Codex 智能体**。所有并发写操作必须在独立 `git worktree` 或完全正交的 Write Scope 内运行。

---

## 1. 角色分工池

| 智能体编号 | 专长模块 | 当前状态 | 绑定分支 / Worktree | 当前任务 | 最近交付/检查 |
| --- | --- | --- | --- | --- | --- |
| `Gemini（主控）` | 架构、设计审核、任务调度、集成与最终验收 | `ACTIVE` | 主工作区（`main`） | 提交阶段 1 基线并派发 Wave 2A | 阶段 1 已验收 |
| `Codex 01` | Rust 核心引擎、公共数据结构、`discovery`、`agent-cli` | `IDLE` | 已归档合入 `main` (`e0fbc9f`) | 待派发 `T-203` | `T-201` 已通过验收（10/10 tests） |
| `Codex 02` | 会话日志解析、格式兼容、`fixtures/sanitized/` | `ACTIVE` | `codex/w2-t202-sanitized-fixtures` (`.worktrees/t202`) | `T-202`（脱敏测试样例集与压测生成脚本） | `gpt-6.3-astra` 执行中 |
| `Codex 03` | SQLite、FTS5 全文索引、数据管理与性能 | `IDLE` | 待分配 | 待领取 `T-205` | - |
| `Codex 04` | 文件监听、异步任务、Tokio 事件总线 | `IDLE` | 待分配 | 待领取 `T-208` | - |
| `Codex 05` | Tauri 2 桌面端、IPC、窗口集成、Windows 打包 | `IDLE` | 待分配 | 待领取 `T-301` | - |
| `Codex 06` | 全局设计系统、Tokens、19 个 `packages/ui` 组件 | `ACTIVE` | `codex/w3-t302-ui-tokens-kit` (`.worktrees/t302`) | `T-302`（`--asv-*` Tokens 与 19 个公共组件库） | `gpt-6.3-astra` 执行中 |
| `Codex 07` | 会话管理、搜索、筛选、前端服务契约 | `IDLE` | 待分配 | 待领取 `T-303` / `T-304` | - |
| `Codex 08` | 2D 时间线、调用链、子智能体关系、Diff、3D 壳 | `IDLE` | 待分配 | 待领取 `T-305` | - |
| `Codex 09` | 脱敏导出、Token/性能统计、设置 | `IDLE` | 待分配 | 待领取 `T-206` / `T-207` / `T-306` | - |
| `Codex 10` | 自动化测试、代码交叉审查、压测、质量保障 | `IDLE` | 只读 / 测试沙箱 | 阶段 1 交叉审查已通过（`APPROVED`） | Round 4 实测通过 |

---

## 2. 活跃 Worktree 清单

- `E:/ai/shishi/.worktrees/t202` -> `codex/w2-t202-sanitized-fixtures`（Codex 02 / `T-202`）
- `E:/ai/shishi/.worktrees/t302` -> `codex/w3-t302-ui-tokens-kit`（Codex 06 / `T-302`）
