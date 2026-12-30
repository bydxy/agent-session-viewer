# agent会话展示开发路线图

## 产品目标

agent会话展示是一款面向 Codex 的本地实时会话观测工具。第一版本只支持 Codex，优先保证本地隐私、低资源占用、增量读取、动画交互和长期格式兼容。

## 阶段 0  项目基础

目标是形成可以持续交付的仓库。

- MIT License
- README、架构文档、贡献指南和安全说明
- 品牌图标和 README Hero 资产
- GitHub Actions 仓库检查
- 明确 Codex 专用边界
- 维护脱敏 fixture 目录

验收结果是新贡献者可以看懂项目定位、启动方式、数据边界和后续任务。

## 阶段 1  Codex Reader 和事件模型

目标是可靠读取 Codex 已落盘内容。

- [x] 自动发现 `CODEX_HOME`
- [x] 支持 `sessions/**/*.jsonl`
- [ ] 解压并读取 `sessions/**/*.jsonl.zst`，v0.1 会明确标记为 unsupported
- [x] 对损坏行继续读取，并保留解析错误和来源定位
- [x] 读取 `session_meta`、`event_msg`、`response_item`、`token_usage_record` 等记录
- [x] 定义稳定的 canonical event model
- [x] 保留 source file、ordinal 和 byte offset
- [x] 对未知事件执行保留和降级展示
- [ ] 持久化 parser version 和版本矩阵

v0.1 验收结果是单个 JSONL 会话可以被完整扫描，单行损坏不会阻断其他事件。Zstandard 解码仍未交付。

## 阶段 2  增量索引和搜索

目标是打开大量历史会话时仍保持低资源。

- [ ] SQLite 索引
- FTS5 全文搜索
- `state_5.sqlite` 作为可选元数据加速来源
- 增量文件哈希和偏移记录
- 会话、回合、事件、工具、错误和 Token 表
- 允许删除并重建索引
- 不把 Codex 内部 SQLite schema 当成唯一协议

验收结果是首次扫描和增量扫描都有明确进度，重启后可以继续工作。

## 阶段 3  实时观测

目标是让 Codex 运行时立即反映到界面。

- [ ] 监听会话目录和当前 rollout 文件
- [ ] 读取新增字节，不重复解析整个文件
- 暂存未完成 JSON 行
- Rust Core 事件总线
- Tauri Event 推送
- [ ] Web 模式使用 SSE 或 WebSocket
- [x] v0.1 使用本地 HTTP API 和 4 秒轮询展示已落盘变化
- 活跃会话、运行状态、子 Agent 和 Token 动态更新
- 允许暂停跟随并回到最新事件

验收结果是 Codex 产生新事件后，界面可以稳定增量展示，并且不会因为 UI 停留在历史位置而跳动。

## 阶段 4  动画 UI 和多视图

目标是形成产品辨识度。

- [x] 会话库、筛选和基础动画
- [x] 单会话时间线
- Agent 父子树
- 工具调用和命令执行图
- 错误与重试状态动画
- 2D 回放控制器
- 可选 3D 会话视图
- 超长会话虚拟滚动
- 原始 JSON 和来源定位面板
- 深色和浅色主题

验收结果是普通会话阅读清晰，复杂分支会话仍可定位，动画不会影响滚动和搜索。

## 阶段 5  跨平台产物和更新

目标是让用户可以稳定安装和升级。

- Tauri Windows 安装包和便携版
- macOS 应用
- Linux AppImage 或 deb
- `agent` CLI
- 本地 Web 模式
- 应用自动更新
- 解析器兼容包更新
- 应用更新失败回滚
- GitHub Release 产物校验

验收结果是应用版本和解析器版本可以分别升级，用户索引和本地设置保持不变。

## 阶段 6  兼容性维护

目标是跟进 Codex 后续变化。

- 按 Codex CLI 或 Desktop 版本维护 fixture
- 记录已验证版本和未验证版本
- 每次 Codex 更新增加脱敏样例
- 新字段先进入 `extensions` 或 `unknown`
- 解析器版本化
- 兼容性回归测试接入 GitHub Actions
- 新格式发布前支持 beta channel

## 版本里程碑

### v0.1.0

Node.js Reader、事件模型、会话索引 API、会话列表、搜索过滤、基础动画时间线和本地轮询 Web shell。Zstandard、SQLite、文件监听和桌面产物不在 v0.1 承诺内。

### v0.2.0

实时监听、工具调用展示、错误定位和会话树。

### v0.3.0

高级动画、3D 视图、导出和跨会话搜索。

### v0.4.0

Windows、macOS、Linux 产物和应用更新。

### v1.0.0

稳定兼容协议、完整测试矩阵、发布文档和可重复安装流程。
