<div align="center">
  <img src="./assets/agent-icon.png" alt="agent会话展示图标" width="128" />
  <h1>agent会话展示</h1>
  <p>面向 Codex 的本地实时会话观测与可视化工具</p>
  <p>
    <a href="https://github.com/bydxy/agent-session-viewer/stargazers"><img src="https://img.shields.io/github/stars/bydxy/agent-session-viewer?style=flat-square&logo=github" alt="GitHub stars" /></a>
    <a href="https://github.com/bydxy/agent-session-viewer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/bydxy/agent-session-viewer?style=flat-square" alt="License" /></a>
    <a href="https://github.com/bydxy/agent-session-viewer/actions"><img src="https://img.shields.io/github/actions/workflow/status/bydxy/agent-session-viewer/ci.yml?style=flat-square&label=checks" alt="Checks" /></a>
    <a href="https://github.com/bydxy/agent-session-viewer/releases"><img src="https://img.shields.io/github/v/release/bydxy/agent-session-viewer?style=flat-square&label=release" alt="Release" /></a>
  </p>
  <p>
    <strong>Codex sessions, made observable.</strong>
  </p>
</div>

![agent会话展示预览](./assets/agent-hero.png)

> agent会话展示是一款本地优先的 Codex 会话查看工具。它读取已经落盘的 Codex 会话记录，把消息、工具调用、命令执行、文件变化、子 Agent、错误和 Token 使用量组织成可搜索、可回放、可实时观测的工程记录。

## 项目状态

仓库当前处于基础骨架阶段。第一版只支持 Codex，并优先建设稳定的读取协议、增量索引和实时事件管线。界面资产和动画方向已经确定，实际桌面程序将在后续里程碑中实现。

## 主要能力

- **实时观测** 监听正在写入的 Codex 会话，增量展示新事件和子 Agent
- **会话时间线** 按事件顺序查看消息、命令、工具、文件修改、错误和结果
- **Agent 会话树** 展示主会话、子 Agent 和分支关系
- **动画执行图** 用状态动画展示等待、执行、成功、失败和重试
- **可选 3D 视图** 用三维节点和流动连线呈现复杂会话
- **跨会话搜索** 搜索标题、工作目录、文件、命令、工具和错误
- **兼容性保护** 识别 Codex 版本，保留未知事件和原始记录定位
- **本地隐私** 原始会话只读处理，默认支持脱敏和离线使用
- **多平台产物** 规划支持 Windows、macOS、Linux、CLI 和本地 Web 模式

## 工作方式

```mermaid
flowchart LR
    A[Codex rollout 文件] --> B[Codex Reader]
    C[state_5.sqlite] --> D[Metadata Index]
    B --> E[Versioned Parser]
    D --> E
    E --> F[Canonical Event Model]
    F --> G[SQLite + FTS5]
    F --> H[Realtime Event Bus]
    G --> I[Search API]
    H --> J[Timeline / Graph / 3D UI]
    I --> J
```

## 技术路线

### 核心层

- Rust Core
- JSONL 和 Zstandard 流式读取
- SQLite 和 FTS5 增量索引
- 文件变化监听和实时事件总线
- 版本化 Codex Parser Adapter
- 原始文件、JSONL ordinal 和字节偏移定位

### 界面层

- Tauri 2 桌面容器
- React 和 TypeScript
- Motion 页面与节点动画
- React Flow Agent 图
- D3 和 SVG 时间线
- Three.js 与 React Three Fiber 3D 视图
- ECharts 统计图表
- TanStack Virtual 超长会话虚拟滚动

### 产物

- Windows 安装包和便携版
- macOS 应用
- Linux AppImage 或 deb
- `agent` CLI
- 本地 Web 版本

## 快速开始

当前阶段用于检查仓库结构：

```bash
npm run check
```

后续版本将提供：

```bash
agent scan
agent serve
agent open --session <session-id>
agent export --session <session-id> --format html
```

## 仓库结构

```text
agent-session-viewer/
├── apps/
│   ├── agent-cli/
│   ├── agent-desktop/
│   └── agent-web/
├── crates/
│   ├── agent-core/
│   └── agent-codex/
├── packages/
│   ├── agent-ui/
│   └── agent-visuals/
├── assets/
├── docs/
├── fixtures/
├── scripts/
└── tests/
```

## 兼容性边界

agent会话展示首个版本只读取本机已经落盘的 Codex 会话文件。它不承诺访问 Codex 服务端未落盘、已清理或不可见的内部状态，也不默认重新执行历史命令。

程序会优先使用 rollout JSONL 或 JSONL.Zstandard 作为记录来源，把 SQLite 作为列表和元数据辅助。解析器会保存无法识别的事件，并在界面显示兼容性状态，而不是因为单个新事件导致整段会话消失。

详细方案见 [Codex 兼容性策略](./docs/COMPATIBILITY.md)。

## 路线图

- [x] 确定产品定位、品牌资产和 MIT 协议
- [x] 确定 Codex 专用数据模型和实时观测方向
- [x] 完成 Rust Core、Tauri、React 和 3D 视图的技术路线
- [ ] 实现 JSONL 和 Zstandard 流式 Reader
- [ ] 实现 Codex 事件标准化和损坏行容错
- [ ] 实现 SQLite 增量索引和全文搜索
- [ ] 实现实时文件监听和事件推送
- [ ] 实现时间线、Agent 树和工具调用图
- [ ] 实现 3D 会话视图和动画回放
- [ ] 实现跨平台构建、应用更新和解析器更新

完整计划见 [开发路线图](./docs/ROADMAP.md)。

## 开源协议

本项目采用 [MIT License](./LICENSE)。

## 参与贡献

欢迎提交 Issue、改进解析器、补充脱敏样例和优化动画交互。请先阅读 [贡献指南](./CONTRIBUTING.md) 和 [安全说明](./SECURITY.md)。
