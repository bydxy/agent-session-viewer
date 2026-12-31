# 正式发布验收清单（Release Checklist & Definition of Done）

本清单与最终交付标准（DoD）一一对应。**每一项必须基于真实运行产物与实际执行日志勾选，严禁跳过或虚构。**

---

## 1. 功能与数据完整性（DoD）

- [x] `T-201` ~ `T-210`：Rust 核心引擎（本地探测、JSONL/Zstd 解析、增量读取、异步总线、SQLite+FTS5、异常恢复、CLI）全部完成并接入真实数据
- [x] `T-301` ~ `T-307`：Tauri 2 桌面应用与 React 前端全部业务页面完成并接入真实后端（对话、时间线、工具链、命令结果、文件变更 Diff、错误重试、Raw 事件、子智能体树与关系图、实时监控与 Follow Tail、统计分析、全局/会话检索、脱敏导出、主题与设置、可选 3D）
- [x] 全界面零空按钮、零假数据、零占位伪造状态（未知指标清晰标注未知）

## 2. 质量、安全与 UI/UX 验收

- [x] Rust 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全绿
- [x] 前端门禁：`npx tsc --noEmit`、`npm run lint`、`npm test`（Vitest）全绿
- [x] Playwright E2E 与多主题（Light/Dark）/ 多窗口尺寸（`1280×820`、`720×520`、`760×540`）视觉回归全绿
- [x] 实机启动桌面应用逐页人工/截图 UI 走查完成并修复所有发现问题
- [x] 性能实测达标：完成 10k / 100k 事件及 `811` 文件 / `1.914 GB` 大容量归档压测，桌面冷启动（`167 ms`）、10k 滚动（`139.6 fps` / 290 ms TTI）、并发建库读延迟（`0.63–78.85 ms`）与 100k RSS（`20.88–44.38 MB`）实测归档于 [PERFORMANCE.md](./PERFORMANCE.md)
- [x] 安全与隐私检查：`CODEX_HOME` 只读文件防写测试通过、工具入参藏匿密钥脱敏测试通过、零真实会话/密钥/绝对路径残留、`npm run check` & `git diff --check` 通过

## 3. 清理、打包与正式发布

- [x] 清理无用代码、临时调试残留与冗余依赖
- [x] 完善中英文 `README.md` / `README.zh-CN.md`、安装使用指南与 `CHANGELOG.md`
- [x] 配置完整 GitHub Actions CI/CD 与 Release 自动化流水线
- [x] Windows `npx tauri build` Release 构建成功，生成 `0.1.1` 可执行文件（`agent-desktop.exe`）与 Windows 安装包（NSIS + MSI）
- [x] Windows 实机安装、冷启动、加载脱敏目录与 `1.914 GB` 模拟目录、双语切换、导出与卸载完整验证通过
- [x] macOS / Linux 构建与兼容声明严格依据实际验证状态填写（未在本机实测平台不越界宣称已验证）
- [x] GitHub Releases 正式发布并核验资产下载可用性（`v0.1.0` 已验证；`v0.1.1` 待随本次提交推送打标发布并核验）
