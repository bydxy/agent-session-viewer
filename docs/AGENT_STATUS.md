# 多智能体调度与运行状态台账（Agent Status）

最大并发上限：**10 个 Codex 智能体**。所有并发写操作必须在独立 `git worktree` 或完全正交的 Write Scope 内运行。

---

## 1. 角色分工池

| 智能体编号 | 专长模块 | 当前状态 | 绑定分支 / Worktree | 当前任务 | 最近交付/检查 |
| --- | --- | --- | --- | --- | --- |
| `Gemini（主控）` | 架构、设计审核、任务调度、集成与最终验收 | `ACTIVE` | 主工作区（`main`） | 审查合并波次并持续推进任务 DAG | `T-101/201/202/203/205/206/207/302` 已合入 |
| `Codex 01` | Rust 核心引擎、公共数据结构、`discovery`、`agent-cli` | `IDLE` | 已归档 `main` (`eb22bc6`) | 待领取 `T-209`（待 `T-204`/`T-208` 就绪） | `T-203` 6/6 通过 |
| `Codex 02` | 会话日志解析、格式兼容、`fixtures/sanitized/` | `ACTIVE` | `codex/w2-t204-parser` (`.worktrees/t204`) | `T-204`（流式 JSONL/Zstd 解析与兼容降级） | 修复顶部行截断并重测中 |
| `Codex 03` | SQLite、FTS5 全文索引、数据管理与性能 | `IDLE` | 已归档 `main` (`c02db91`) | 待领取 `T-403` | `T-205` 6/6 通过（含增量 FTS5） |
| `Codex 04` | 文件监听、异步任务、Tokio 事件总线 & 统计 | `IDLE` | 已归档 `main` (`d4a0b36`) | 待领取 `T-208`（待 `T-204` 合入即发） | `T-207` 6/6 通过 |
| `Codex 05` | Tauri 2 桌面端、IPC、窗口集成、Windows 打包 | `IDLE` | 待分配 | 即将预先锁定 Tauri 依赖并领取 `T-301` | - |
| `Codex 06` | 全局设计系统、Tokens、19 个 `packages/ui` 组件 | `IDLE` | 已归档 `main` (`dc05d6c`) | 待领取 `T-402` | `T-302` 9/9 通过 + 构建绿 |
| `Codex 07` | 会话管理、搜索、筛选、前端服务契约 | `ACTIVE` | `codex/w3-t303-services-types` (`.worktrees/t303`) | `T-303`（TS 1:1 契约、双端服务适配与全局快捷键） | 已完成 `canonical.ts`/`errors.ts` |
| `Codex 08` | 2D 时间线、调用链、子智能体关系、Diff、3D 壳 | `IDLE` | 待分配 | 待领取 `T-305` | - |
| `Codex 09` | 脱敏导出、Token/性能统计、设置 | `IDLE` | 已归档 `main` (`a29f88e`) | 待领取 `T-306` | `T-206` 6/6 通过（脱敏+原子导出） |
| `Codex 10` | 自动化测试、代码交叉审查、压测、质量保障 | `IDLE` | 只读 / 测试沙箱 | 待领取 `T-210` / `T-401` | Round 4 实测通过 |

---

## 2. 活跃 Worktree 清单

- `E:/ai/shishi/.worktrees/t204` -> `codex/w2-t204-parser`（Codex 02 / `T-204`）
- `E:/ai/shishi/.worktrees/t303` -> `codex/w3-t303-services-types`（Codex 07 / `T-303`）
