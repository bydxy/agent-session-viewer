# 已知问题与修复追踪

所有状态以当前工作区实测为准。历史记录不代替本轮验证。

## 待修复（Open）

| Bug ID | 严重程度 | 问题描述 | 当前状态 | 下一步 |
| --- | --- | --- | --- | --- |
| `REL-001` | 低 | Codex（`gpt-6.3-astra`）第 8 轮提交前 `APPROVED`、远程 CI（Ubuntu/Windows）及 macOS/Linux 宿主打包实测尚未完成 | Open | 取得 Codex 第 8 轮 `APPROVED` 后提交推送 `main` 并通过云端 CI 与 `v0.1.2` Release 流水线验证 |
| `PLAT-001` | 低 | 非 Windows 宿主机（macOS/Linux）本地打包尚未在对应环境实测 | Open | 先完成 Windows 全量打包/装卸验证与云端 Ubuntu CI，待对应宿主完善后补充签名与打包实测 |

## 本轮已验证的修复（Resolved）

| 区域 / Bug ID | 问题描述与修复摘要 | 回归验证证据 |
| --- | --- | --- |
| `BUG-014` (`T-505` Round 7 收口) | 移除误入未推送本地分支的未脱敏宿主机扫描报告及其引用，回正本地基准至 `origin/main`；[AGENT_STATUS.md](./AGENT_STATUS.md) 中的 Codex 会话 UUID 替换为脱敏占位符；`watcher_tests::db_write_actor_run_and_shutdown_preserve_accepted_writes` 改为执行真实 `upsert_file_batch` 持久化并在 `shutdown()` 后通过 `IndexStore::open_read_only` 逐条校验持久状态且消除恒真断言 | Debug + Release Rust `94/94`、Clippy 0、Vitest `14 文件 / 51 测试`、`npm run check`、`verify-contracts.mjs`、`git diff --check`、Playwright `5/5` 全绿 |
| `BUG-013` (`T-505` Round 6 整改) | `DbWriteActor::run` 在 `tx_slot` 锁内原子入队消除与 `shutdown()` 的 TOCTOU；`.jsonl.zst` 写入前增加 `O(1)` 内存全流校验防跨分块局部入库；`redact_path_display`/`is_safe_source_file`/`format_warning`/`safe_path_display`/`tracing::warn!`/`source_diagnostics` 全链路脱敏；`list_sessions_paged`/`get_session_detail`/`search_events_paged` 使用 WAL `unchecked_transaction` 快照；Desktop watcher relay 改用 OS 线程 `blocking_recv()` 在 `CurrentThread` 等全运行时确定性 join；前端 `DETAIL_PAGE_LIMIT = 500` 统一、可视化状态补图形+文字双编码、`zh-CN` `vizActivityDesc` 修正、`FileTree` Token 化与 `ComponentGallery` 全量渲染 `C043, C059-C100` | Rust Release `94/94`（Debug `agent-core` `77/77` + `agent-desktop` `10/10`）、Clippy 0、Vitest `14 文件 / 51 测试`、Playwright `5/5`（`274 ms` / `164.9 fps` / `truncatedTabs === []`）、CLI `10k`/`100k`（100k `44.11 MB`）、NSIS `0.1.2`（`3.69 MiB`）装卸、桌面 `1.914 GB`（`205 ms` 窗口 / `236 ms` 退出 / `4.78 ms` 核心中止）与源 `SHA-256` 零改 |
| `BUG-012` (`T-505` Round 5 整改) | Zstd EOF drain 改用显式 `match reader.read` 透传错误；`agent-cli` 统一单个 `DbWriteActor` + `IndexStore::open_read_only` + HTTP `/api/index/rebuild` 生命周期锁、`Handle::sse` 先订阅后读快照、`/api/state` 真实 `indexing_in_progress` 及 `/api/export` SHA-256 预览票据校验；Desktop `ReadConnPool` 与 worker 统一走只读 SQLite、`shutdown` 错误清 `indexing_in_progress` + `idle`、同步关闭等待 relay 退出；`open_confined_regular_file` 校验原始路径段 symlink、`redact_path_display` 脱敏相对路径 UUID、`read_source_snippet` 输出诊断告警；前端补充 `FlowGraphView` 边展示、`WaterfallView` 取消虚构 `0 ms`、`ActivityView` ISO 日期验证与事件回跳、`React.lazy` 分包、`EventInspectorPanel` `rawLoaded` 区分 `null`、`advanced.tsx`/画廊/项目树全量 EN+`zh-CN` 本地化及 `ActivityHeatmap` 无障碍命名 | Rust `89/89`、Clippy 0、Vitest `14 文件 / 50 测试`、Playwright `5/5`（`148.1 fps` / `truncatedTabs === []`）、CLI `10k–100k`（100k `44.02 MB`）、NSIS `0.1.2`（`3.68 MiB`）静默装卸、桌面 `1.914 GB`（`173 ms` 窗口 / `63 ms` 退出 / `12.13 ms` 核心中止）与源 `SHA-256` 零改 |
| `BUG-011` (`T-505` Round 4 与视觉回归) | 统一 `discovery` 限域、pure-Rust `sha256_hex`、`SCHEMA_VERSION="6"` 同流 `PrefixDigest`、`get_event_raw_for_session`、`search_events_paged`、移除 `Deref::expect`、修复 `EventInspectorPanel` 序列 ref 防自取消与工具栏 9 Tab 自然宽度防截断 | 同上全套自动化与实机回归通过 |
