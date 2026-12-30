# 已知问题与修复追踪（Bugs）

所有在开发、交叉审查、UI 实机检查或压测中发现的问题均记录于此，遵循“**发现问题 -> 分析根因 -> 修改代码 -> 重新测试 -> 确认修复**”闭环。

---

## 待修复（Open）

| Bug ID | 关联任务 | 严重程度 | 问题描述 | 根因分析 | 状态 | 修复记录与回归验证 |
| --- | --- | --- | --- | --- | --- | --- |
| （当前暂无未解决业务 Bug） | - | - | - | - | - | - |

---

## 已修复历史（Resolved）

| Bug ID | 发现阶段 | 问题描述 | 修复方案与回归验证 |
| --- | --- | --- | --- |
| `BUG-001` | 阶段 1 审查 | `CanonicalEvent` 缺少 `extensions` 与 `EventStatus` 完整定义；组件规范与 Token 文档在圆角/抽屉宽度/时长及 `.gitignore` 对 `fixtures/sanitized/` 例外上存在偏差 | 在 [ARCHITECTURE.md](./ARCHITECTURE.md)、[DESIGN_TOKENS.md](./DESIGN_TOKENS.md)、[UI_COMPONENTS.md](./UI_COMPONENTS.md)、[UX_GUIDELINES.md](./UX_GUIDELINES.md)、[.gitignore](../.gitignore) 与 [scripts/check-repository.mjs](../scripts/check-repository.mjs) 统一修正；`npm run check` 与 Codex Round 4 验证通过 |
| `BUG-002` | 阶段 1 审查 | PowerShell 直接调用 `npm` 受 `npm.ps1` ExecutionPolicy 阻断 | 环境验证确认经由 `cmd /c "npm ..."` 或 `npm.cmd` 可稳定执行 Node `v24.24.0` / npm `11.10.1` |
