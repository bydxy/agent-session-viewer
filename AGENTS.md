# agent会话展示（Agent Session Viewer）Codex 通用行为规范

本文件是所有编码智能体（Codex）接入本仓库时的**强制首读约束**。开始任何任务前，请先阅读本文件与下表列出的对应阶段规范；违反以下红线或擅自修改冻结规范的提交将被直接拒收。

---

## 1. 项目边界与不可妥协红线

- **首个版本范围**：v0.1 仅支持本机 **Codex** 会话数据（`CODEX_HOME` / `~/.codex`）。
- **原始文件绝对只读**：绝不以写模式打开、修改、截断、重命名或删除任何 Codex 原始文件；绝不重放或执行会话记录中的历史命令。
- **默认纯本机、展示与导出脱敏**：默认无外网遥测或上传；对外展示、剪贴板快捷脱敏复制与分享导出均经过 `redact` 脱敏引擎，且导出必须由用户显式确认脱敏预览。
- **容错与未知事件保留**：单行解析错误生成 `parse_error` 事件而不阻断读取；未知字段与新事件类型保留完整 `raw` 与 `extensions` 并降级展示。
- **数据模型与视图解耦**：解析、索引、监听、脱敏全部留在 Rust Core（`crates/agent-core`）；桌面、CLI 与 Web 共用同一 Canonical Event Model；2D 时间线为默认主视图，3D 为可选替换层。
- **SQLite 可重建原则**：本地 SQLite + FTS5 仅作加速索引，源文件 rollout 永远是唯一事实来源；所有增量读取必须记录 `source.file`、`source.line` 与 `source.byte_offset`。

---

## 2. 编码、视觉与协同禁令

1. **禁止擅自改动冻结规范**：严禁 Codex 智能体私自修改技术架构（`docs/ARCHITECTURE.md`）、Design System / Design Tokens（`docs/DESIGN_SYSTEM.md`、`docs/DESIGN_TOKENS.md`）、公共组件契约（`docs/UI_COMPONENTS.md`）、公共 IPC / Canonical Event 接口或全局基础样式；确需变更必须先向主控架构师（Gemini）提交变更说明并等待批准。
2. **禁止范围外改动（Write Scope）**：严格只在本次工单授权的目录/文件列表与分配的独立 `git worktree` 内开发，禁止触碰主工作区或他人未合并目录。
3. **禁止违反视觉红线**：严禁出现大面积渐变背景、全屏 `backdrop-filter` 模糊、卡片多重堆叠、彩色左边框竖条（`border-left`）、原生 `<select>`、过大的按钮/标题或传统后台模板风格；UI 样式必须 100% 消费 `--asv-*` Tokens。
4. **禁止静默吞错与生产 Panic**：Rust 生产路径严禁 `.unwrap()` / `.expect()` / `panic!()`；文件读取失败绝不允许伪装为空列表；TypeScript 严禁 `any`、`@ts-ignore` 与 `dangerouslySetInnerHTML`。
5. **禁止泄露敏感资产与虚假声明**：严禁提交真实 Codex 会话、账号标识、Token、密钥、本机绝对路径或 Git 远程凭据；严禁将未经实测验证的 Codex 版本、平台安装包或测试写成“已支持 / 已通过”。

---

## 3. 交付与验证铁律

1. **TDD 闭环**：新功能与 Bug 修复必须**先写失败测试并运行确认失败**，再编写最小实现使其通过。
2. **沙箱隔离**：自动化测试必须覆盖隔离 `CODEX_HOME`、`HOME`、`USERPROFILE` 到临时目录（`TempDir`），严禁读写宿主机真实目录或发起外部网络请求。
3. **实测通过才可汇报完成**：提交或回报前必须实际执行受影响测试（`cargo fmt`、`cargo clippy`、`cargo test`、`tsc --noEmit`、`npm run lint`、`npm test` 等适用项）、`npm run check` 与 `git diff --check`，并在输出中如实记录执行命令与结果。

---

## 4. 详细规范索引（按需加载）

| 规范文档 | 职责范围 | 何时必须先读 |
| --- | --- | --- |
| [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) | 技术路线、目录边界、Canonical Model、IPC 契约、SQLite/Tokio 规范 | 涉及任何跨模块结构、数据模型、API 或数据库时 |
| [docs/CODE_STANDARDS.md](./docs/CODE_STANDARDS.md) | Rust / TypeScript / CSS / Git 提交与审查细则 | 所有编码任务开工前 |
| [docs/DESIGN_SYSTEM.md](./docs/DESIGN_SYSTEM.md) | 极简桌面视觉原则、对比度红线与 10 项禁止行为 | 涉及任何前端页面或视觉样式时 |
| [docs/DESIGN_TOKENS.md](./docs/DESIGN_TOKENS.md) | `--asv-*` 颜色、字体、间距、圆角、边框、阴影与动效参数 | 编写任何 CSS / UI 样式前 |
| [docs/UI_COMPONENTS.md](./docs/UI_COMPONENTS.md) | 19 个公共组件的精确尺寸、交互与状态规范 | 开发或消费 `packages/ui` 组件前 |
| [docs/UX_GUIDELINES.md](./docs/UX_GUIDELINES.md) | 窗口尺寸、三栏自适应、滚动纪律、DPI 与快捷键 | 涉及布局、滚动、快捷键或桌面窗口交互时 |
| [docs/PERFORMANCE.md](./docs/PERFORMANCE.md) | 启动/内存/FPS 基线、流式读取、FTS5 与虚拟滚动约束 | 涉及解析、索引、监听或长列表渲染时 |
| [docs/SECURITY.md](./docs/SECURITY.md) | 只读边界、脱敏正则与位置限制、Tauri Capabilities/CSP | 涉及文件读写、脱敏、导出、命令/链接处理时 |
| [docs/TESTING.md](./docs/TESTING.md) | 14 项质量门禁、守卫测试、压测与失败处理流程 | 编写测试及提交验收前 |
| [docs/COMPATIBILITY.md](./docs/COMPATIBILITY.md) | Codex 源文件格式清单、兼容状态与降级契约 | 涉及解析器字段映射与新事件格式兼容时 |
| [docs/AGENT_WORKFLOW.md](./docs/AGENT_WORKFLOW.md) | Gemini 与多 Codex 并发协作规则、Worktree 与审查流程 | 领取多智能体并发工单时 |
| [docs/DEVELOPMENT.md](./docs/DEVELOPMENT.md) | 本地环境搭建、日常检查命令与 Fixture 制作流程 | 初次搭建或本地调试构建前 |
| [docs/DECISIONS.md](./docs/DECISIONS.md) | 核心架构、视觉与工程决策记录（ADR） | 对既有架构取舍存疑或提议变更时 |
| [docs/ROADMAP.md](./docs/ROADMAP.md) | 分阶段里程碑与发布策略 | 核对当前所处阶段与目标范围时 |
