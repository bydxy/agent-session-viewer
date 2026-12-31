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
| `BUG-003` | `T-401` E2E | `useAsyncQuery` 导致 `/api/stats` 每秒 25 次轮询风暴；SQLite 会话排序将无时间戳字符串排在有效时间戳之前；紧凑视图默认抽屉遮挡与 Tab 文本挤压 | 在 `useAsyncQuery.ts` 改为 `loaderRef` 隔离、在 `index/mod.rs` 修复 `IS NOT NULL` 排序优先级并补单测、调整 `<960px` 响应规则；Playwright 3/3 回归通过 |
| `BUG-004` | `T-210` 守卫 | 工具参数（`function_call.arguments`）以字符串化 JSON 存储时，`Redactor` 原先仅做顶层掩码导致内嵌字段泄露且重复脱敏计数不为零 | 更新 `crates/agent-core/src/redact.rs` 支持递归解析内嵌 JSON 与行内 KV 正则掩码，并补 `redact_export_tests` 回归通过 |
| `BUG-005` | `T-403` 压测 | `parser`/`watcher` 整文件全量构造与克隆 `CanonicalEvent` 造成 50k/100k 事件峰值 RSS 分别达 `400.64 MB` / `790.91 MB`，且全量统计在 Rust 端反复解析 JSON | 实现 1,000 条流式分块入库、`get_session_summary_by_source` 免加载事件、`prepare_cached` + `RETURNING rowid` 与纯 SQL `compute_stats_overview`，峰值 RSS 降至 `20.88 MB` |
| `BUG-006` | `T-402` 桌面实机 | Windows 受限环境 `KnownFolders` 失败导致 `app_data_dir()` 返回 `unknown path` 触发 setup 崩溃；桌面窗口 Maximize 图标误用向下箭头、侧边栏标题区空白且打开历史会话误跳尾部 | 新增 `resolve_data_dir_with` 多级回退、替换 `maximize`/`restore` 图标、补 `Sessions` 计数标题并限制首次加载历史会话不误滚尾部；实机 `1942×1286` 截图与 5/5 `desktop_ipc_tests` 通过 |
| `BUG-007` | `T-504` 大容量实测 | 面对本机 811 文件 / 1.91 GB `CODEX_HOME` 时，桌面启动阶段在 `DesktopBackend::new` 与 `ArchiveWatcher::start` 同步阻塞 `sync_once()` 导致窗口长时间无法弹出、写锁阻塞 UI 查询及正则重复编译 | 移除启动同步扫描并改为 WAL 读写连接分离 + `sync_codex_home_streaming` 倒序分批推送、`Redactor::shared()` + `Cow` 快路径、`count_sessions` / `event_belongs_to_session` SQL O(1) 优化与前端 `archive://updated` 限流；811 文件 / 1.914 GB 模拟实测窗口 `167 ms` 秒开、首批会话 `125.66 ms` 呈现、关闭窗口 `108 ms` 干净退出 |
| `BUG-008` | `T-504` E2E 回归 | 倒序索引（父会话先于子会话）暴露 `subagents` 表因 `spawn_event_id IS NULL` 唯一键不折叠而生成重复子会话；`useI18n()` 每次渲染返回新 `t` 闭包导致 `ExportPreviewDialog` 输入目标路径时反复重置预览；English 界面下未传 `'en-US'` 导致日期沿用系统中文格式 | 在 `index/mod.rs` upsert 阶段合并相同 `(session_id, parent_session_id)` 并补充 Rust 倒序单测、`selectors.ts` 前端去重；在 `i18n/index.ts` 缓存语言级稳定 `t` 引用；在 `SessionSidebar.tsx` 显式传入 `'en-US'`/`'zh-CN'`；全部 5 项 Playwright 端到端与 10/10 `index_tests` 通过 |
| `BUG-009` | 云端 CI | Ubuntu CI `git diff --check` 因 9 个前端 TS 文件末尾多出空行失败；Windows CI 未安装 Chromium 导致 Playwright 无法启动 | 清除 9 个文件末尾空行并固定 `.github/workflows/ci.yml` 在 Windows 任务执行 Playwright 前运行 `npx playwright install chromium` |
