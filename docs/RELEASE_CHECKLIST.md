# 正式发布验收清单

本清单只记录本工作区当前可复核的结果。未在本轮执行或尚未完成签字的发布步骤保持未完成。

## 当前已验证（Windows 本机最终代码实测）

- [x] Rust 格式化（`cargo fmt --check`）、Clippy（`cargo clippy --workspace --all-targets -- -D warnings`）与工作区全套测试（Debug 与 Release 均 **94/94**：`agent-core` 77、`agent-desktop` 10、`agent-cli` 7）通过。
- [x] 前端严格类型检查（`npm run typecheck`）、ESLint（`npm run lint`）、Vitest（**14 文件 / 51 测试**）与 Vite 生产构建通过（主 JS `391.17 kB` + 按需视图分包 / 主 CSS `64.16 kB`）。
- [x] `npm run check`、`node tests/rust/verify-contracts.mjs` 与 `git diff --check` 通过；仓库内已清除一切真实宿主机 Codex 元数据与明文会话标识。
- [x] Playwright E2E（**5/5**，含 `1280×820` / `760×540` / `720×520` 浅深色与 EN/`zh-CN` 视觉截图、`truncatedTabs === []` 零截断校验及 10k 基线 TTI `248 ms` / FTS `17.9 ms` / `157.9 fps`）通过。
- [x] `--release` 基准测试（`10k`/`100k` CLI 峰值 `32.79`/`44.11 MB` RSS）与 `811` 文件 / `1.914 GB` 隔离模拟压测（原生窗口 `205 ms` 秒开、退出 `236 ms`、核心中止 `4.78 ms`、源 SHA-256 `5/5` 零改）通过。
- [x] Windows Release `npx tauri build`（NSIS `3.69 MiB` / MSI `5.34 MiB`）与静默安装、实机启动（`1942×1286`，宿主 RSS `33.43 MB`，`8/8` 源 SHA-256 零改）、静默卸载及注册表清理验证通过。
- [x] 功能矩阵 `F001-F100`、创新矩阵 `I001-I050` 与组件矩阵 `C001-C100`（含 5 个二维视图与交互画廊 `C043, C059-C100` 实际渲染）均已核对登记证据。

## 仍待完成的发布门槛

- [ ] 提交 `main` 前通过 OpenAI Codex（`gpt-6.3-astra`）第 8 轮交叉审查签字（`APPROVED`）。
- [ ] 提交并推送 `main` 后通过 GitHub Actions 远程双平台 CI（Ubuntu + Windows）。
- [ ] 推送 `v0.1.2` Tag 触发远程 Release 构建并核验 GitHub Release 产物与 SHA-256 可下载性；macOS/Linux 本地打包待在对应宿主机补充验证。
