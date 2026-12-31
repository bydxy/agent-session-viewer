# 当前整体开发进度

> 本页只记录本工作区中本轮实际执行并可复核的结果。没有在当前工作区重新运行的历史结果不会写成当前通过。

## 已完成

- 旧空间时间线代码、路由、样式、测试和导出入口已删除，工作台保留二维视图。
- 完成 Codex 第 1–7 轮全部安全、并发、UI 与测试整改：`DbWriteActor::run` 与 `shutdown` 投递原子化消除竞态并验证实库持久化；`.jsonl.zst` 首趟 `O(1)` 内存全流解压校验防止跨分块局部提交；`redact_path_display` 与 `is_safe_source_file` 全量清洗绝对路径后缀与相对 UUID/邮箱/令牌；`discovery::format_warning`、`safe_path_display`、`search_events_paged` 告警及 `source_diagnostics` 错误消息全量脱敏；`list_sessions_paged`/`get_session_detail`/`search_events_paged` 采用 WAL `unchecked_transaction` 快照；Desktop watcher relay 改用 OS 线程 `blocking_recv()` 在全运行时（含 `CurrentThread`）确定性 join；前端详情分页统一 `DETAIL_PAGE_LIMIT = 500`、二维可视化状态补齐图形+文字双编码、`zh-CN` `vizActivityDesc` 本地化、`FileTree` 替换 `14px` 为 `--asv-space-4`、`ComponentGallery` 覆盖渲染全部 `C043, C059-C100` 组件，并移除包含真实环境元数据的扫描文档及台账中的会话 UUID。

## 当前验证

| 类别 | 命令 / 场景 | 本轮实测结果 |
| --- | --- | --- |
| Rust 全门禁与单测 | `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 与 `cargo test --release --workspace` | 通过，Debug 与 Release 工作区均 **94/94** 通过（`agent-core` 77、`agent-desktop` 10、`agent-cli` 7） |
| 前端类型、Lint 与构建 | `npm run typecheck`、`npm run lint`、`npm run build` | 通过，主 JS `391.17 kB`（gzip `121.27 kB`）+ 按需视图分包 `9.67 kB`/`18.06 kB`、主 CSS `64.16 kB` |
| 前端单元测试 | `npm test`（Vitest） | 通过，**14 个文件、51 个测试**通过 |
| 仓库与契约守卫 | `npm run check`、`node tests/rust/verify-contracts.mjs`、`git diff --check` | 通过 |
| Playwright 端到端与 10k 基线 | `npx playwright test` | 通过，**5/5** 通过（含 EN/`zh-CN`、`truncatedTabs === []`、10k TTI `248 ms` / FTS `17.9 ms` / `157.9 fps`） |
| CLI `--release` 大规模压测 | `python tests/rust/benchmark.py --skip-build` | 通过（10k `550.75 ms` / `32.79 MB`；100k `7422.28 ms` / `44.11 MB`） |
| 1.914 GB（811 文件）核心与桌面 | `bench-191gb-backend.ps1`、`bench-191gb.ps1` | 通过（核心首批 `115.81–121.53 ms`、中止 `4.78 ms`、热重开 `4.02 s`；桌面窗口 `205 ms` 秒开、退出 `236 ms`、`5/5` 源 SHA-256 零改） |
| Windows `v0.1.2` 构建与装卸 | `npx tauri build`、`verify-installer.ps1` | 通过（NSIS `3.69 MiB` / MSI `5.34 MiB`，静默安装 0、实机 `1942×1286` RSS `33.43 MB`、`8/8` 源 SHA-256、静默卸载清理） |

## 尚未完成

- Codex（`gpt-6.3-astra`）第 8 轮提交前最终审核（`APPROVED`）待执行。
- macOS/Linux 构建、远程 CI 流水线与 `v0.1.2` GitHub Release 推送发布待 Codex `APPROVED` 后推进。
