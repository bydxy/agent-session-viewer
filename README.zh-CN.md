<div align="center">
  <img src="./assets/agent-icon.png" alt="agent会话展示图标" width="144" />
  <h1>agent会话展示</h1>
  <p>Agent Session Viewer · Codex 本地会话查看与可视化工具</p>
  <p><a href="./README.md">English</a> · <a href="./docs/ROADMAP.md">开发路线图</a> · <a href="./CONTRIBUTING.md">参与贡献</a></p>
  <p>
    <img src="https://img.shields.io/badge/status-foundation-orange?style=flat-square" alt="基础阶段" />
    <img src="https://img.shields.io/badge/scope-Codex--only-6e56cf?style=flat-square" alt="仅支持 Codex" />
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

<p align="center">
  <img src="./assets/agent-hero.png" alt="Codex 会话观测仪表盘概念图" width="960" />
</p>
<p align="center"><sub>概念预览图。首个可运行查看器完成后，会替换为真实界面截图或 GIF。</sub></p>

> **早期基础版本**  
> agent会话展示面向 Codex 本地会话记录，目标是把消息、工具调用、命令、文件变化、错误、子 Agent 和 Token 使用量整理成可搜索、可解释、可视化的工程记录。v0.1 已交付只读 JSONL Reader、规范化事件模型、会话索引 API、带动画的本地 Web 界面和轮询刷新。SQLite 索引、文件监听、Zstandard 解码、桌面打包和 3D 视图仍在路线图中。

## 项目是什么

agent会话展示是一款 **Codex 会话查看器**、**Codex 会话日志浏览器**，也是一个计划中的 **AI 编程 Agent 可观测工具**。

它读取当前机器上已经落盘并且当前用户可见的 Codex 数据，保持原始文件只读，并尽量保留事件来源位置。项目是独立社区项目，不是 OpenAI 或 Codex 官方工具。

## 为什么需要它

| 使用场景 | 计划提供的能力 |
| --- | --- |
| 查看长时间 Codex 会话 | 按时间顺序查看消息、响应、工具调用、命令结果、错误和文件变化。 |
| 理解 Agent 为什么分支或重试 | 展示主会话、子 Agent、分支关系和执行图。 |
| 定位一次失败从哪里开始 | 搜索错误、命令输出、工具调用链和原始记录位置。 |
| 在本机分析开发记录 | 以本地优先为设计方向，不把原始会话作为云端数据源。 |
| 应对 Codex 格式变化 | 使用版本化解析器，保留未知记录并显示兼容性状态。 |

## 当前状态

当前仓库已经包含可启动的本地 Web 基础版本，下面区分已交付能力和计划能力。

| 模块 | 状态 | 说明 |
| --- | --- | --- |
| 产品定位与路线图 | 可用 | 产品边界和版本里程碑已经写入文档。 |
| 架构与兼容性方案 | 可用 | 数据流、解析策略和更新边界已经写入文档。 |
| 仓库结构检查 | 可用 | npm run check 检查公开仓库骨架。 |
| Codex Rollout Reader | 已交付 | 流式读取 Codex JSONL，容忍损坏行，保留未知记录，并在 v0.1 明确标记 `.jsonl.zst` 暂不支持。 |
| 事件标准化 | 已交付 | 生成包含记录类型、payload 类型、会话 ID、行号、字节偏移和兼容性状态的规范化事件。 |
| 会话索引 API | 已交付 | 先读取 `session_index.jsonl` 快速展示列表，再按需加载 Rollout 详情。 |
| 实时观测 | 预览版 | Web 界面通过轮询反映本地变化，文件监听和增量偏移仍在开发中。 |
| 时间线与会话界面 | 已交付 | 本地 Web MVP 提供搜索、过滤、统计卡片、事件时间线、原始事件查看和 reduced motion 支持。 |
| 动画执行图与 3D 视图 | 计划中 | 已记录交互和渲染方向，待后续版本实现。 |
| 本地 Web 输出 | 已交付 | Node.js 服务已在 Windows 临时 Codex fixture 上完成启动和 API 验证。 |
| Windows、macOS、Linux 桌面产物和 CLI | 计划中 | 每个平台完成打包和实际验证后再标记为支持。 |

## 计划中的产品体验

### 会话总览

按项目、日期、模型、工具和错误筛选本机可见的 Codex 会话。

### 实时时间线

跟随正在写入磁盘的会话。半行 JSON、文件轮换和解析警告应当被单独展示，不影响其他事件。

### 工具调用链

查看用户消息、模型响应、工具调用、命令输出、文件变化、错误、重试和最终结果之间的关系。

### Agent 会话树

展示主会话、子 Agent、并行分支、等待状态、失败节点和恢复路径。

### 详情检查器

在可用时打开原始事件元数据、JSONL 序号和字节偏移，方便回到证据来源。

### 可选 3D 视图

为大型会话图提供轻量三维空间视图。3D 是计划中的可视化层，不是核心查看功能的前置条件。

## 数据来源与兼容边界

- **主要事件来源** 是本机 Codex Home 中已经落盘的 Rollout JSONL 和 JSONL.Zstandard 文件。
- **可选元数据来源** 包括 session_index.jsonl、state_5.sqlite 和 thread_history_1.sqlite，用于列表、过滤、回合信息和父子关系补充。
- **SQLite 是加速层**，不是唯一事实来源。索引可以删除，并从原始记录重新构建。
- **只处理已落盘且当前可见的数据**。服务端状态、已经删除的会话，以及当前账号或文件权限无法访问的数据不在承诺范围内。
- **加密推理字段可能不完整**。只能展示本机存在且可读取的摘要或元数据，不能承诺解码不可见内容。
- **回放默认是事件回看**。它重建和查看时间线，不默认重新执行历史命令，也不修改源文件。
- **向前兼容是尽力而为**。未知事件应被保留并标记兼容性状态，未来 Codex 格式仍需要脱敏样例和验证。

详细内容请阅读 [Codex 兼容性策略](./docs/COMPATIBILITY.md)。

## 架构概览

~~~mermaid
flowchart LR
    A[已落盘的 Codex Rollout 文件] --> B[流式 Reader]
    C[可选 SQLite 元数据] --> D[元数据适配器]
    B --> E[版本化解析器]
    D --> E
    E --> F[规范化事件模型]
    F --> G[可重建本地索引]
    F --> H[增量事件流]
    G --> I[搜索与过滤]
    H --> J[时间线与图形界面]
    I --> J
~~~

格式相关的读取层与可视化层分离，便于 Codex 更新后单独调整解析器。

- Reader 和 Parser 负责 JSONL、半行、损坏记录和版本标记，并会识别 `.jsonl.zst` 来源。v0.1 暂时只明确报告不支持解压，避免误称为已兼容。
- 规范化事件提供消息、工具、命令、文件、Agent、错误、Token 和来源定位。
- 索引和搜索用于加速浏览，不替代原始记录。
- UI 和动画只渲染记录，不执行记录中的命令或脚本。

详见 [架构文档](./docs/ARCHITECTURE.md)。

## 计划技术栈

| 层级 | 方向 | 主要职责 |
| --- | --- | --- |
| 核心 Reader | Rust | 流式读取、解压、解析、来源定位和低开销文件监听。 |
| 桌面壳 | Tauri 2 | 提供轻量级本地桌面分发能力。 |
| 界面 | React、TypeScript | 会话列表、时间线、详情、过滤和可访问性。 |
| 动画 | Motion、SVG | 状态过渡、时间线播放和 reduced motion。 |
| 图形 | React Flow、D3 | 会话树、工具调用图和大型事件导航。 |
| 3D | Three.js、React Three Fiber | 大型会话的可选空间视图。 |
| 索引 | SQLite、FTS5 | 可重建本地索引和全文搜索。 |
| 性能 | TanStack Virtual | 长会话虚拟化渲染。 |

这些是计划组件，不代表基础版本已经交付对应运行时。

## 开发检查

当前仓库可以启动本地 Web MVP，并且不会写入 Codex 源文件。

### 前置条件

- Node.js 20 或更高版本
- Git

### 运行检查

~~~bash
git clone https://github.com/bydxy/agent-session-viewer.git
cd agent-session-viewer
npm run check
npm test
npm start
~~~

打开 `http://127.0.0.1:4317`。如果需要查看其他 Codex Home，可在启动前设置 `CODEX_HOME`。服务默认只绑定 `127.0.0.1`，也可以使用 `AGENT_SESSION_PORT` 修改本地端口。

预期输出：

~~~text
Repository checks passed. Verified 22 required files and bilingual README markers.
~~~

首个版本是 Node.js 本地 Web 基础版本。CLI、桌面程序和原生核心命令会在真正实现并验证后补充到这里。

## 隐私与安全

项目面向开发者自己的本地记录，安全方向包括：

- 以只读方式访问源会话文件和本地数据库。
- 把消息、工具参数、命令输出和文件内容当作不可信文本处理。
- 不执行会话记录中出现的命令或脚本。
- 默认保持本地处理，不启用后台遥测。
- 导出前隐藏或脱敏账号标识、绝对路径、Git 远程地址、Token、密钥和敏感参数。
- 公开 fixture 必须人工脱敏，不能提交真实会话、凭据、患者数据或私有仓库地址。
- 导出必须由用户显式触发。

脱敏不能保证识别所有秘密。分享前必须人工检查导出文件。安全问题请阅读 [SECURITY.md](./SECURITY.md)。

## 开发路线

### 基础阶段

- [x] 产品名称、定位、MIT 协议和仓库治理
- [x] Codex-only 范围和本地兼容边界
- [x] 架构、兼容性、安全和贡献文档
- [x] AI 生成品牌图标和概念预览图

### MVP Reader

- [x] 发现本机 Codex Home 和已落盘会话
- [x] 流式读取 JSONL，并明确报告暂不支持 JSONL.Zstandard
- [x] 标准化 Rollout 记录、payload 类型、兼容性状态和 Token 使用量元数据
- [x] 保留未知记录、损坏行和源定位
- [ ] 构建可重建 SQLite 和 FTS5 索引

### MVP Viewer

- [x] 会话列表、搜索、过滤、来源定位时间线和原始事件查看
- [x] 通过本地轮询刷新新落盘的记录
- [ ] 活跃会话实时文件监听和增量偏移
- [ ] Agent 树和工具调用图
- [ ] 显式选择并脱敏后导出报告

### 产品化

- [ ] 动画时间线和执行图
- [ ] 可选 3D 会话视图
- [ ] Windows、macOS、Linux、CLI 和本地 Web 构建
- [ ] 应用更新通道与独立解析器兼容更新
- [ ] 性能、可访问性和 fixture 回归矩阵

完整计划请看 [开发路线图](./docs/ROADMAP.md)。

## 常见问题

### 能读取云端 Codex 会话吗？

不能。项目读取当前机器上可见且已经落盘的数据。

### 能展示完整思维链吗？

不作此承诺。只能展示本机实际存在且可读取的内容，包括可用的摘要和元数据。

### 会重新执行历史命令吗？

不会。计划中的回放模式只重建事件时间线，默认不执行历史命令。

### 会修改原始 Codex 文件吗？

设计上以只读方式处理源会话。v0.1 已包含 Node.js Reader 运行时和本地 Web API，不会写入或执行源记录。

### 这是官方 Codex 工具吗？

不是。agent会话展示是独立社区项目。

### 会支持新的 Codex 版本吗？

未知字段会尽量保留并降级显示，但未来格式必须通过脱敏 fixture 验证后再宣布兼容。

## 参与贡献

你可以贡献代码、脱敏 fixture、解析器观察、设计反馈、文档和测试。

1. 阅读 [CONTRIBUTING.md](./CONTRIBUTING.md)。
2. 开始大型改动前先查看开放 Issue。
3. 不要上传私有 Codex 会话，使用最小化的人工脱敏 fixture。
4. 行为改动应附带测试或可复现检查。
5. 尽量将解析器改动和界面改动分开。

项目遵循 [行为准则](./CODE_OF_CONDUCT.md)。

## 开源协议

本项目采用 [MIT License](./LICENSE)。

如果这个项目帮助你理解 AI 编程会话，欢迎 Star 仓库并关注 Reader、Parser 和时间线里程碑。如果你拥有 Codex 格式样例，请贡献脱敏 fixture，不要上传私有会话。

