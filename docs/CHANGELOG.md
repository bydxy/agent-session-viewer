# 功能变更记录（Changelog）

遵循 Keep a Changelog 规范记录每个里程碑与重要交付，所有条目的兼容性和性能数字均以实测为依据。

---

## [Unreleased]

### Added
- `T-302`：初始化前端 Monorepo（`packages/ui` 与 `apps/web`），实现全套 `--asv-*` Tokens（Light/Dark、`html.win`、`--asv-dpx`/`--asv-scrollbar-w`）、19 个公共基础/业务组件与静态视觉红线测试。
- `T-207`：实现 `crates/agent-core/src/stats.rs` 真实统计聚合与纯整数 RFC3339 会话耗时计算（缺失字段严格保留 `None`/未知计数）。
- `T-202`：建立 `fixtures/sanitized/` 脱敏 Codex 测试样例集（含基础回合、工具调用、子智能体、Zstd 压缩、空文件/半行/损坏行/未知事件、脱敏回归样例、`state_5.sqlite` 样例及确定性 10k/100k 压测脚本）。
- `T-201`：建立 Rust Workspace（`crates/agent-core`、`crates/agent-cli`），冻结核心数据结构（`CanonicalEvent`、`SourceLocation`、`CompatibilityStatus`、`EventStatus`、`SessionSummary`、`SessionDetailPage`、`SearchHit`、`AppDiagnostics`、`ExportPreview`、`StatsOverview`、`SessionSourceAdapter`、`CoreError`）并通过严格静态门禁与单元测试。
- 完成阶段 1 全套工程与设计系统规范基线（`AGENTS.md`、`GEMINI.md`、`ARCHITECTURE.md`、`CODE_STANDARDS.md`、`DESIGN_SYSTEM.md`、`DESIGN_TOKENS.md`、`UI_COMPONENTS.md`、`UX_GUIDELINES.md`、`PERFORMANCE.md`、`SECURITY.md`、`TESTING.md`、`AGENT_WORKFLOW.md`、`DEVELOPMENT.md`、`DECISIONS.md`、`ROADMAP.md`）。
- 升级仓库静态守卫 [scripts/check-repository.mjs](../scripts/check-repository.mjs) 与 CI 检查流水线 [.github/workflows/ci.yml](../.github/workflows/ci.yml)。
- 建立持久化任务管理台账（`TASKS.md`、`PROGRESS.md`、`BUGS.md`、`AGENT_STATUS.md`、`CHANGELOG.md`、`NEXT.md`、`RELEASE_CHECKLIST.md`）。
