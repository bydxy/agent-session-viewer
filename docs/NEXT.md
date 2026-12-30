# 当前断点与下一步行动（Next Breakpoint）

> 若发生上下文重置、会话中断或工具配额暂停，恢复后请**优先读取本文件与 [TASKS.md](./TASKS.md)、[PROGRESS.md](./PROGRESS.md)** 直接接续，禁止从头重复规划。

---

## 1. 当前工作断点

- **当前动作**：Wave 3B 全部业务前端已合入 `main`（进度 `13 / 24 = 54.2%`，30/30 Vitest + 43/43 Rust tests）；正在收尾 `T-208` 与 `T-307`，同时由主控完成 `apps/web/src/App.tsx` 三栏桌面工作台全量联调集成。
- **环境说明**：
  - `rustup`、`rustc 1.101.0` / `cargo 1.101.0` / VS 18、Node `v24.24.0` / npm `11.10.1` 已就绪；354 个 Rust 包已锁定离线缓存于 `Cargo.lock`。
  - Windows PowerShell 中调用 npm/node 脚本使用 `cmd /c "npm ..."`；Rust Codex 调度传 `--offline --add-dir "%USERPROFILE%\.cargo"`。

---

## 2. 紧接执行的后续任务队列

1. **合入 `T-208` 并同时拉起 `T-209` 与 `T-301`**：
   - `T-208` 合入后立即同时派发 `T-209`（`Codex 01`：`agent-cli` + `127.0.0.1` 本地 Web SSE 服务）与 `T-301`（`Codex 05`：Tauri 2 桌面宿主完整 IPC + Windows 自定义标题栏/单实例/WorkArea 恢复），并接续 `T-210`（10k/100k 压测与只读防写守卫）。
2. **主工作台 `App.tsx` 与懒加载 3D 合流**：
   - 完成 `apps/web/src/App.tsx`（三栏自适应断点、可拖拽分割、Toolbar/快捷键、Follow Tail/Inspector/Analytics/Export/Settings 闭环），待 `T-307` 通过即接入顶部视图切换 Tab。
3. **阶段 5（`T-401` ~ `T-503`）**：Playwright E2E 与双主题多分辨率截图逐项排查打磨、100k 压测调优、Windows `.exe` 与安装包真实安装运行卸载验证及 GitHub 发布。
