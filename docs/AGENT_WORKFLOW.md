# 多智能体协作机制（Multi-Agent Workflow）

本文档制定主控智能体 **Gemini** 与并行执行智能体 **Codex**（正式开发阶段最多允许 **10 个 Codex 并行**）之间的分工、隔离、契约冻结、交叉审查与集成验收机制。

---

## 1. 角色分工与职责边界

| 角色 | 职责与权限范围 | 明确禁止事项 |
| --- | --- | --- |
| **Gemini（主控调度与架构负责人）** | 总体架构设计、Design System 维护、公共接口冻结、任务拆解与派单、冲突裁决、交叉审查、集成测试、ADR 与路线图更新、最终向用户交付验收 | 不放任多智能体同时修改同一文件；不跳过验证直接汇报完成 |
| **Codex Worker（具体模块执行者）** | 在分配的独立分支与 `git worktree` 内编写失败测试、最小实现、模块内重构、运行本地检查与修复审查意见 | 严禁擅自修改架构边界、Design System/Tokens、全局样式、公共 IPC/Event 契约或超出授权目录的文件 |

---

## 2. 上下文前置阅读铁律

任何 Codex 智能体启动后，必须先按顺序读取上下文后再动代码：
1. 必读通用约束：[AGENTS.md](../AGENTS.md)
2. 必读对应领域规范：
   - 后端 Rust Worker：`docs/ARCHITECTURE.md`、`docs/CODE_STANDARDS.md`、`docs/PERFORMANCE.md`、`docs/SECURITY.md`、`docs/TESTING.md`、`docs/COMPATIBILITY.md`
   - 前端 UI Worker：`docs/DESIGN_SYSTEM.md`、`docs/DESIGN_TOKENS.md`、`docs/UI_COMPONENTS.md`、`docs/UX_GUIDELINES.md`、`docs/CODE_STANDARDS.md`、`docs/TESTING.md`
3. 必读本次工单附带的**冻结契约片段**与**允许写入的文件清单（Write Scope）**。

---

## 3. 任务拆分、并行度与文件所有权控制

### 3.1 波次（Wave）与最大并发控制
- 并行调度采用**依赖波次（Wave）机制**：同属一个 Wave 的多个子任务必须在文件修改范围和数据依赖上彼此正交。
- **最大并发硬上限为 10 个 Codex 实例**。按物理模块而非按“代码层猜测”切分任务，确保任意两个活跃 Worker 的 Write Scope 零交集。

### 3.2 文件修改权限矩阵（示例）

| Worker 类型 | 允许写入路径白名单 | 严格只读/禁止写入文件 |
| --- | --- | --- |
| `core-parser` | `crates/agent-core/src/parser/**`、`fixtures/sanitized/**` | `model.rs`、`index/**`、`docs/*`、`apps/*` |
| `core-index` | `crates/agent-core/src/index/**`、`crates/agent-core/tests/index_*` | `parser/**`、`model.rs`、`docs/*` |
| `core-watcher` | `crates/agent-core/src/watcher.rs`、`crates/agent-core/tests/watcher_*` | `index/**`、`redact.rs`、`docs/*` |
| `core-redact` | `crates/agent-core/src/redact.rs`、`export.rs`、相关单测 | `parser/**`、`watcher.rs`、`apps/*` |
| `desktop-host` | `apps/desktop/src-tauri/**`（除冻结 IPC 清单外需获批） | `crates/agent-core/**`、`packages/ui/**` |
| `ui-tokens-kit` | `packages/ui/src/tokens/**`、`packages/ui/src/components/**`（仅组件建设期单人持有） | `crates/**`、业务页面私有状态 |
| `ui-feature-*` | `apps/web/src/features/<feature>/**`（严格消费 `packages/ui`） | `packages/ui/src/tokens/**`、全局样式、`apps/desktop/**` |

**全局锁定保护文件**（未经 Gemini 专门下发“架构/契约更新工单”禁止任何开发 Worker 触碰）：
- `AGENTS.md`、`GEMINI.md`、`docs/*.md`
- `Cargo.toml`（Workspace 根依赖清单）、`package.json`（公共依赖与检查脚本）
- `crates/agent-core/src/model.rs`、`apps/desktop/src-tauri/capabilities/**`
- `packages/ui/src/tokens/*.css` 及全局 reset/layout 样式

---

## 4. Git 分支与 Worktree 隔离管理

1. **一任务一分支一 Worktree**：
   - 主仓库工作区（`main` 或当前集成分支）专属于 Gemini 调度与集成验证。
   - 每个 Codex Worker 必须绑定独立分支与独立 Git Worktree：
     - 分支命名：`codex/w<波次号>-<task-slug>`（例如 `codex/w1-parser-jsonl`）。
     - Worktree 位置：置于仓库同级独立目录（如 `../.asv-worktrees/<task-slug>`），严禁嵌套在被扫描目录内。
2. **只读预览 vs 读写实现**：
   - 仅做代码审计、架构核对或方案验证时，使用只读沙箱调用 Codex（`read-only`）。
   - 仅在明确授权编码的工单中使用隔离 Worktree 读写权限，并限定工作目录为其专属 Worktree 根目录。
   - **Detached HEAD / 无分支 Worktree 约束**：创建正式编码 Worktree 一律使用 `-b codex/w<波次>-<slug>` 绑定具名分支；仅在只读巡检/复核等特殊情况允许使用 `git worktree add --detach`。若 Worker 因中断处于 Detached HEAD 状态而产生了局部有效改动，恢复前必须先执行 `git switch -c codex/recover-<slug>` 建立分支固定提交，严禁将游离 HEAD 直接丢弃或绕过分支合入。

---

## 5. 公共接口冻结与共享组件管理

1. **契约先行冻结（Interface Freeze）**：
   - 每个阶段编码 Wave 启动前，Gemini 先统一定义并锁定：
     - Rust ↔ TypeScript 的 `CanonicalEvent`、`SourceLocation`、IPC Command 入参/返回值与 Event 名称；
     - `packages/ui` 公共组件 Props 与 `--asv-*` Design Tokens。
   - Worker 严格面向已冻结的 Trait / TypeScript Interface / Mock 数据开发；发现接口确有缺陷时，必须中止修改接口并将问题作为 `BLOCKER` 上报 Gemini，由 Gemini 统一升级版本并同步通知所有受影响方。
2. **共享组件治理与防重复开发**：
   - 启动 Wave 前，Gemini 检查当前已有公共组件清单（[UI_COMPONENTS.md](./UI_COMPONENTS.md)）与工具模块，避免两位 Worker 在各自目录重复实现弹窗、下拉选择、路径脱敏或时间格式化函数。
   - 业务页面开发期间如需新增跨模块公共控件，必须先由单个 `ui-tokens-kit` 工单合入 `packages/ui` 并补齐单测，再开放给下游页面消费。

---

## 6. 上下文共享与标准派单模板

由于 Codex Sub-session 不继承 Gemini 对话历史，每张派发工单必须包含以下 6 段自包含信息：

```text
[Task ID & Branch]    w2-core-watcher / codex/w2-core-watcher
[Goal]                明确实现目标与边界（不含无关扩展）
[Read First]          必读规范文档路径 + 当前基准提交或冻结接口文件
[Write Scope]         允许创建或修改的精确文件/目录白名单
[Forbidden]           禁止触碰的路径、依赖、全局样式与设计反模式提醒
[TDD & Acceptance]    先写失败测试的要点 + 必须实测通过的命令列表 + 汇报格式要求
```

Worker 完成时须返回结构化交接报告：**Commit SHA / 变更文件列表 / 失败测试前置记录 / 实测命令与完整输出 / 遗留风险或阻塞项**。

---

## 7. 任务进度记录、防冲突与中断恢复

### 7.1 进度追踪状态机
Gemini 在本轮调度中维护清晰的任务状态台账（每张工单处于以下之一）：
`Pending` → `InProgress`（记录 Worktree 与分支名）→ `InReview` → `Rework`（附具体修订项，最多返工 3–5 轮）→ `Verified` → `Integrated`（已合入集成分支并跑通门禁） / `Blocked`。

### 7.2 并行冲突预防与裁决
- 通过 Write Scope 互斥预防 95% 以上的合并冲突；若因共用导入文件（如 `mod.rs`、`index.ts`、`Cargo.lock`）出现冲突：
  1. 禁止 Worker 私自覆盖集成分支代码；
  2. 由 Gemini 在集成分支执行 `git merge --no-ff` 或 cherry-pick 逐个消解冲突；
  3. 冲突解决后必须**重新执行双方模块的单元/集成测试与守卫检查**。

### 7.3 任务中断、超时与恢复机制
- 若某个 Codex Worker 因超时、配额耗尽或进程中断未能完成：
  1. 保留其 `git worktree`、未提交改动及对应的会话恢复 ID；
  2. Gemini 检查 `git status` 与现有测试通过度：若主体思路正确且上下文可续，则恢复同一会话续做（`resume`）；若改动污染范围或已偏离规范，则清理并基于干净基准重建新 Worktree 拆小重派；
  3. 任何未经过审查与门禁验证的残余 Worktree 严禁合入集成或主分支。

---

## 8. 代码交叉审查与模块集成验收流程

1. **单工单审查（Per-Worker Gate）**：
   - Gemini 逐行检查 Git Diff：确认未超出 Write Scope、遵守 `CODE_STANDARDS.md` / `SECURITY.md` / `DESIGN_SYSTEM.md`、无重复逻辑、新测试确能捕获失效场景。
   - 非平凡改动或高风险模块（如解析器状态机、脱敏正则、并发锁、IPC 边界），Gemini 调度另一只读 Codex 视角或自身做第二意见交叉审查（聚焦边界漏洞、竞态与漏脱敏）。
2. **波次集成验收（Wave Integration Gate）**：
   - 按拓扑依赖顺序将同一 Wave 通过单审的分支合并至临时集成分支；
   - 每次合并后执行受影响全量测试 + `npm run check` + `git diff --check`；
   - 整个里程碑全部 Wave 合入后，在纯净环境下按 [TESTING.md](./TESTING.md) 执行全套质量门禁（包含 Release 构建、内存/冷启动基准、50k 压测与视觉回归），全部通过后方可更新 [ROADMAP.md](./ROADMAP.md) 并向用户提交验收。
