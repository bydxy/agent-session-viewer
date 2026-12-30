# 当前断点与下一步行动（Next Breakpoint）

> 若发生上下文重置、会话中断或工具配额暂停，恢复后请**优先读取本文件与 [TASKS.md](./TASKS.md)、[PROGRESS.md](./PROGRESS.md)** 直接接续，禁止从头重复规划。

---

## 1. 当前工作断点

- **当前动作**：已合入 `T-204` 与 `T-303` 至 `main`（进度 `10 / 24 = 41.7%`）；当前并行推进 `T-208`（Tokio 监听与增量同步引擎）及前端 Wave 3B（`T-304`、`T-305`、`T-306`）。
- **环境说明**：
  - `rustup`、`rustc 1.101.0` / `cargo 1.101.0` / VS 18、Node `v24.24.0` / npm `11.10.1` 已就绪；354 个 Rust 包已锁定离线缓存于 `Cargo.lock`。
  - Windows PowerShell 中调用 npm/node 脚本使用 `cmd /c "npm ..."`；Rust Codex 调度传 `--offline --add-dir "%USERPROFILE%\.cargo"`。

---

## 2. 紧接执行的后续任务队列

1. **后端收口（`T-208` -> `T-209` / `T-301` -> `T-210`）**：
   - `T-208` 合入后立即同时派发 `T-209`（`Codex 01` CLI + `127.0.0.1` 本地 Web 模式）与 `T-301`（`Codex 05` Tauri 2 桌面宿主完整 IPC + 自定义标题栏/单实例/WorkArea 窗口恢复），并启动 `T-210`（10k/100k 压测与只读防写守卫）。
2. **前端合流与 3D 懒加载（Wave 3B -> `App.tsx` + `T-307`）**：
   - `T-304`、`T-305`、`T-306` 通过审查与 Vitest 门禁并入 `main` 后，由主控集成为完整三栏工作台 `apps/web/src/App.tsx` 并启动 `T-307`（按需动态分包 3D 空间视图）。
3. **阶段 5（`T-401` ~ `T-503`）**：Playwright E2E 与双主题多分辨率截图逐项排查打磨、100k 压测调优、Windows `.exe` 与安装包真实安装运行验证及 GitHub 发布。
