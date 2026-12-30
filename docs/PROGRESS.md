# 当前整体开发进度（Progress）

> 更新时间：`T-502` Windows Release 安装包（NSIS `3.64 MiB` / MSI `5.26 MiB` / `.exe` `14.42 MiB`）与本机安装->冷启动->加载->卸载全流程验证已通过，当前已完成 23 / 24 项任务（`95.8%`），立即执行 `T-503` GitHub 推送、Release 发布与资产下载核验。

---

## 1. 总体进度统计

- **当前所处阶段**：阶段 5 正式发布（本地构建/测试/安装卸载闭环已完成，执行 GitHub Release 与远程验证）
- **总任务数**：`24`（阶段 1: `1` / 阶段 2: `10` / 阶段 3-4: `7` / 阶段 5: `6`；当前：`23 Done / 1 InProgress / 0 TODO`）
- **已完成任务**：`23 / 24`（`95.8%`，完成 `T-101`、`T-201`~`T-210`、`T-301`~`T-307`、`T-401`~`T-403`、`T-501`、`T-502`）
- **正在进行**：`T-503`（推送 `main` 分支、创建 `v0.1.0` Release、上传 Windows 产物并核验下载可用）

---

## 2. 分阶段里程碑看板

| 阶段 | 包含任务 | 已完成 | 进行中 | 待开发 | 阻塞 | 完成率 |
| --- | --- | --- | --- | --- | --- | --- |
| 阶段 1：规范与设计系统基线 | `T-101` | 1 | 0 | 0 | 0 | 100% |
| 阶段 2：`agent-core`、索引、监听与 CLI | `T-201` ~ `T-210` | 10 | 0 | 0 | 0 | 100% |
| 阶段 3/4：Tauri 2 桌面宿主与 2D/3D 前端 | `T-301` ~ `T-307` | 7 | 0 | 0 | 0 | 100% |
| 阶段 5：E2E/压测优化与正式发布 | `T-401` ~ `T-503` | 5 | 1 | 0 | 0 | 83.3% |

---

## 3. 已完成与最近里程碑验证摘要

- **`T-502`（Windows 打包与实机安装/卸载闭环）**：执行 `npx tauri build` 生成 `agent-desktop.exe`（`14.42 MiB`）、NSIS 安装包（`3.64 MiB`）与 MSI 安装包（`5.26 MiB`）；在隔离沙箱中完成 NSIS `/S` 静默安装、安装版 `1942×1286` HiDPI 冷启动截图、7 会话 / 53 事件加载（SHA-256 源只读 8/8 不变）与 `/S` 卸载及 HKCU 注册表清理校验。

- **`T-501`（依赖清理、CI/CD 升级与文档定稿）**：`cargo clippy -- -W unused-crate-dependencies` 零冗余告警，升级 [ci.yml](../.github/workflows/ci.yml)（Ubuntu Core/Web + Windows Desktop/E2E）与 [release.yml](../.github/workflows/release.yml)，更新双语 `README` 与全套台账。
- **`T-402`（Windows Tauri 2 实机窗口核验 `1565a64`）**：实机启动 Release 版 `agent-desktop.exe` 并截取 `1942×1286` HiDPI 实况图；修复受限会话下 KnownFolders `unknown path` 崩溃回退（`ASV_DATA_DIR`/环境变量兜底）、修正 Maximize/Restore 窗口控制图标、完善 `Sessions` 侧边栏标题与初始时间线停驻首位，验证 `window_state.json` 持久化、只读 SHA-256 零修改（8/8）与 `34.84 MB` 宿主进程 RSS。
- **`T-403`（10k/50k/100k 流式分块与 SQL 聚合优化 `16badbc`）**：落地 `parse_rollout_incremental_chunked`（1,000 条提交一批）、`get_session_summary_by_source`、`prepare_cached` + `RETURNING rowid` 与纯 SQL `compute_stats_overview`，100k 事件扫描峰值 RSS 由 `790.91 MB` 降至 `20.88 MB`（降幅 37.9x），50k 由 `400.64 MB` 降至 `20.73 MB`；10k Playwright 压测测得冷启 TTI `361 ms`、FTS5 RTT `20.3 ms`、虚拟滚动 `148 fps`（仅挂载 14–23 DOM 行）。
- **`T-401`（Playwright E2E 与视觉回归 `a6adadb`）**：新增 Light/Dark 与 `1280×820`、`760×540`、`720×520` 三断点浏览器自动化验收，修复 `/api/stats` 轮询风暴、SQLite 会话排序、`<960px` 紧凑首屏与标签重叠问题。
- **`T-210`（契约守卫与嵌套 JSON 脱敏 `6ba5831`）**：新增跨层 IPC/HTTP 契约守卫（`verify-contracts.mjs`）、多 fixture SHA-256 只读防写测试与 10k/100k CLI 基准脚本；补全工具字符串化 JSON 参数脱敏覆盖。
