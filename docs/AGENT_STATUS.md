# 多智能体调度与运行状态台账（Agent Status）

最大并发上限：**10 个 Codex 智能体**。所有并发写操作必须在独立 `git worktree` 或完全正交的 Write Scope 内运行。

---

## 1. 角色分工池

| 智能体编号 | 专长模块 | 当前状态 | 绑定分支 / Worktree | 当前任务 | 最近交付/检查 |
| --- | --- | --- | --- | --- | --- |
| `Gemini（主控）` | 架构、设计审核、任务调度、集成与最终验收 | `ACTIVE` | 主工作区（`main`） | 派发 `T-210` 并安装 `@playwright/test` / `@tauri-apps/cli` 准备 `T-401`~`T-503` | `T-209`/`T-301` 合入；55/55 Rust + 35/35 Vitest + 0 warnings |
| `Codex 01` | Rust 核心引擎、公共数据结构、`discovery`、`agent-cli` | `IDLE` | 已归档 `main` | 待命收尾与文档同步 | `T-209` 3/3 `cli_tests` 通过 |
| `Codex 02` | 会话日志解析、格式兼容、`fixtures/sanitized/` | `IDLE` | 已归档 `main` (`811b31b`) | 待后续兼容回归测试 | `T-204` 9/9 通过（全套 43/43） |
| `Codex 03` | SQLite、FTS5 全文索引、数据管理与性能 | `IDLE` | 已归档 `main` (`c02db91`) | 待领取 `T-403` 性能深度调优 | `T-205` 6/6 通过（含增量 FTS5） |
| `Codex 04` | 文件监听、异步任务、Tokio 事件总线 & 统计 | `IDLE` | 已归档 `main` (`0b5530a`) | 待领取压测优化协作 | `T-208` 全套 48/48 通过 |
| `Codex 05` | Tauri 2 桌面端、IPC、窗口集成、Windows 打包 | `IDLE` | 已归档 `main` | 待领取 `T-402`/`T-502` Windows 实机验证与打包 | `T-301` 4/4 `desktop_ipc_tests` 通过 |
| `Codex 06` | 全局设计系统、Tokens、19 个 `packages/ui` 组件 | `IDLE` | 已归档 `main` (`dc05d6c`) | 待领取 `T-402` 视觉走查精修 | `T-302` 9/9 通过 + 构建绿 |
| `Codex 07` | 会话管理、搜索、筛选、前端服务契约 | `IDLE` | 已归档 `main` (`5cd7172`) | 待领取视觉联调支持 | `T-304` 23/23 通过 |
| `Codex 08` | 2D 时间线、调用链、子智能体关系、Diff、3D 壳 | `IDLE` | 已归档 `main` (`4e82eb4`) | 待领取 `T-402` 视觉联调 | `T-305` 与 `T-307` 已合入并通过 |
| `Codex 09` | 脱敏导出、Token/性能统计、设置 | `IDLE` | 已归档 `main` (`57fe785`) | 待领取发布辅助 | `T-306` 25/25 通过 |
| `Codex 10` | 自动化测试、代码交叉审查、压测、质量保障 | `ACTIVE` | `codex/w2-t210-integration` (`.worktrees/t210`) | `T-210`（跨层 IPC/只读 SHA-256 守卫与 10k/100k 压测） | Round 4 实测通过 |

---

## 2. 活跃 Worktree 清单

- `E:/ai/shishi/.worktrees/t210` -> `codex/w2-t210-integration`（Codex 10 / `T-210`）
