# 当前断点与下一步行动（Next Breakpoint）

> 若发生上下文重置、会话中断或工具配额暂停，恢复后请**优先读取本文件与 [TASKS.md](./TASKS.md)、[PROGRESS.md](./PROGRESS.md)** 直接接续，禁止从头重复规划。

---

## 1. 当前工作断点

- **当前动作**：已完成 `T-208`、`App.tsx` 三栏工作台集成与 `@asv/ui/timeline3d` 懒加载 3D 视图合流（进度 `15 / 24 = 62.5%`，35/35 Vitest + Vite 独立分包 + 48/48 Rust Core 测试）；正在运行并等待 `T-209`（`agent-cli`）与 `T-301`（Tauri 2 桌面端）交付。
- **环境说明**：
  - `rustup`、`rustc 1.101.0` / `cargo 1.101.0` / VS 18、Node `v24.24.0` / npm `11.10.1`、Microsoft Edge 已就绪；354 个 Rust 包已锁定离线缓存于 `Cargo.lock`。
  - Windows PowerShell 中调用 npm/node 脚本使用 `cmd /c "npm ..."`；Rust Codex 调度传 `--offline --add-dir "%USERPROFILE%\.cargo"`。
  - 待阶段 5 前从官方源补齐 Playwright 测试包、`@tauri-apps/cli` 与 Windows NSIS/WiX 打包器。

---

## 2. 紧接执行的后续任务队列

1. **审查合并 `T-209` 与 `T-301` 并启动 `T-210`**：
   - 合入 `agent-cli` 与 `apps/desktop/src-tauri` 全套 IPC 后，立即派发 `Codex 10` 执行 `T-210`（全工作区集成、跨层 IPC 契约守卫、`CODEX_HOME` SHA-256 防写守卫、10k/100k 索引初测）。
2. **阶段 5（`T-401` ~ `T-503`）**：Playwright E2E 与双主题多分辨率截图逐项排查打磨、真实启动 Tauri 桌面窗口及 127.0.0.1 Web 端目视调优、10k/100k 全链路压测优化、Windows `.exe` 与安装包实机安装运行卸载验证及 GitHub Releases 正式发布。
