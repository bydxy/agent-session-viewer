# 功能矩阵 F001-F100

本文件是 v0.1.2 的验收账本。状态只表示当前仓库中可追溯的实现或测试证据，不把规划项写成已完成。

覆盖范围：产品功能

| ID | 验收主题 | 状态 | 证据或下一步 |
| --- | --- | --- | --- |
| F001 | 产品功能：001 | Implemented | crates/agent-core/src/discovery.rs |
| F002 | 产品功能：002 | Implemented | archived_sessions 扫描与警告 |
| F003 | 产品功能：003 | Implemented | parse_error 事件保留 |
| F004 | 产品功能：004 | Implemented | unknown/raw/extensions 降级保留 |
| F005 | 产品功能：005 | Implemented | SQLite 可重建索引 |
| F006 | 产品功能：006 | Implemented | FTS5 搜索 |
| F007 | 产品功能：007 | Implemented | 增量 watcher |
| F008 | 产品功能：008 | Implemented | Redactor 脱敏 |
| F009 | 产品功能：009 | Implemented | 导出预览确认 |
| F010 | 产品功能：010 | Implemented | SQL 统计概览 |
| F011 | 产品功能：011 | Implemented | AppState 数据源诊断 |
| F012 | 产品功能：012 | Implemented | SessionSidebar 项目树 |
| F013 | 产品功能：013 | Implemented | 二维时间线 |
| F014 | 产品功能：014 | Implemented | 分析看板 |
| F015 | 产品功能：015 | Implemented | 设置与诊断页 |
| F016 | 产品功能：016 | Implemented | 本地 HTTP API |
| F017 | 产品功能：017 | Implemented | Tauri IPC |
| F018 | 产品功能：018 | Implemented | memory client 测试适配 |
| F019 | 产品功能：019 | Implemented | Vitest/Rust 集成测试 |
| F020 | 产品功能：020 | Implemented | 仓库检查与二维化守卫 |
| F021 | 完整会话事件分页 | Implemented | `get_session_detail` 默认 500、上限 2000，前端虚拟时间线支持分段加载 |
| F022 | 事件原始记录懒加载 | Implemented | `get_event_raw` 与 Timeline raw tab 按需请求 |
| F023 | 智能体执行流程图 | Implemented | `features/visualizations/Visualizations.tsx` `FlowGraphView` |
| F024 | 多智能体泳道图 | Implemented | `SwimlaneView` 按 actor 分组并联动事件检查器 |
| F025 | 工具调用瀑布图 | Implemented | `WaterfallView` 保留未知时间跨度并使用 ordinal-only 降级 |
| F026 | 文件变更聚合视图 | Implemented | `FileChangesView` 从真实 patch/command 摘要提取文件统计 |
| F027 | 活动日历统计视图 | Implemented | `ActivityView` 按真实时间戳聚合事件、错误和工具调用 |
| F028 | 组件交互画廊 | Implemented | `features/gallery/ComponentGallery.tsx` |
| F029 | 项目偏好持久化 | Implemented | apps/web/src/features/sessions/projectGrouping.ts loadProjectPreferences；project-grouping.test.ts |
| F030 | 项目自定义名称显示 | Implemented | SessionSidebar 使用 projectDisplayLabel |
| F031 | 项目收藏标记显示 | Implemented | SessionSidebar 读取 favorite 偏好并显示状态符号 |
| F032 | 多条件会话筛选 | Implemented | SessionSidebar 的搜索、状态和兼容性筛选 |
| F033 | 跨项目全文搜索 | Implemented | GlobalSearchPanel 与 FTS5 search_events |
| F034 | 脱敏导出预览 | Implemented | ExportPreviewDialog 与 export preview/confirm IPC |
| F035 | 来源诊断中心 | Implemented | SettingsPanel DiagnosticsCard 与 /api/diagnostics |
| F036 | 索引重建操作 | Implemented | SettingsPanel rebuildIndex 与 agent-core rebuild_reset |
| F037 | 实时归档更新 | Implemented | SessionSidebar subscribeArchiveUpdates 与 watcher SSE |
| F038 | 长列表虚拟滚动 | Implemented | SessionSidebar useVirtualizer 与 TimelineWorkspace |
| F039 | 事件检查器联动 | Implemented | EventInspectorPanel 接收 selected CanonicalEvent |
| F040 | 原始事件按需读取 | Implemented | get_event_raw 与 raw tab |
| F041 | 快捷键导航 | Implemented | useGlobalShortcuts 与 shortcuts.test.ts |
| F042 | 双语界面切换 | Implemented | i18n LanguageProvider 与 App 语言切换 |
| F043 | 浅色深色主题 | Implemented | useAppPreferences theme tokens |
| F044 | 动效减弱设置 | Implemented | reducedMotion preference 与 CSS media guard |
| F045 | 可调侧栏与检查器 | Implemented | sidebar/inspector width preferences |
| F046 | 紧凑窗口抽屉布局 | Implemented | App compactWindow Drawer 分支 |
| F047 | 本地只读状态栏 | Implemented | App.asv-status-bar 显示数据源与索引计数 |
| F048 | 窗口控制按钮 | Implemented | Tauri Windows minimize/maximize/close IPC |
| F049 | 会话导出 Markdown/JSON | Implemented | ExportPreviewDialog formats |
| F050 | 统计总览与未知 Token | Implemented | AnalyticsDashboard 与 StatsOverview |
| F051 | JSONL 增量偏移恢复 | Implemented | agent-core parser incremental offset and watcher tests |
| F052 | Zstandard rollout 读取 | Implemented | parser parse_internal_chunked zstd decoder |
| F053 | archived_sessions 归档扫描 | Implemented | discovery discover_sources and discovery tests |
| F054 | 坏符号链接隔离 | Implemented | discovery scan warnings continue on symlink |
| F055 | session_index 元数据别名 | Implemented | read_session_index_hints id/thread_id/title/cwd aliases |
| F056 | 未知字段 raw/extensions 保留 | Implemented | CanonicalEvent data/extensions/raw fields |
| F057 | 逐行 parse_error 事件 | Implemented | parser parse_reader_chunked preserves malformed lines |
| F058 | 工具调用请求输出配对 | Implemented | parser call_id/turn_id extraction and tool status |
| F059 | 子智能体关系 | Implemented | SessionDetailPage subagents and MultiAgentPanel |
| F060 | 事件源位置定位 | Implemented | SourceLocation file/line/byte_offset persisted in SQLite |
| F061 | FTS5 片段搜索 | Implemented | IndexStore search_events with snippets |
| F062 | 会话分页 API | Implemented | HTTP/Tauri get_session_detail offset/limit contract |
| F063 | 会话总数与游标 | Implemented | list_sessions next_cursor contract |
| F064 | Watcher 追尾去重 | Implemented | watcher source cursor and incremental tests |
| F065 | Watcher 归档完成通知 | Implemented | ArchiveUpdateBatch indexing_in_progress |
| F066 | SQLite WAL 索引 | Implemented | IndexStore schema and WAL setup |
| F067 | 索引重建保护 | Implemented | rebuild_reset source-derived tables only |
| F068 | 模型 Token 汇总 | Implemented | StatsOverview model and token aggregation |
| F069 | 工具错误统计 | Implemented | StatsOverview tools calls/errors |
| F070 | 错误/未知兼容性统计 | Implemented | diagnostics parse_errors and unknown_events |
| F071 | 实时 SSE 归档更新 | Implemented | agent-cli SSE archive updates endpoint |
| F072 | Tauri IPC 客户端 | Implemented | apps/desktop backend commands and tauri client |
| F073 | HTTP 客户端 | Implemented | apps/web services/http.ts |
| F074 | 内存客户端测试适配 | Implemented | apps/web services/memory.ts |
| F075 | 错误态可重试 | Implemented | SessionSidebar retry action |
| F076 | 冷启动目录选择 | Implemented | selectCodexHome and cold start empty state |
| F077 | 读取源路径脱敏 | Implemented | safe_path_display and Redactor path handling |
| F078 | 剪贴板脱敏复制 | Implemented | services/redaction.ts and inspector clipboard flow |
| F079 | 诊断报告警告展示 | Implemented | SettingsPanel source warning rows |
| F080 | 数据源切换刷新 | Implemented | SettingsPanel select home invalidates and reloads |
| F081 | 用户消息结构化展示 | Implemented | TimelineWorkspace event card actor/kind rendering |
| F082 | 推理事件结构化展示 | Implemented | TimelineWorkspace reasoning block and compatibility badge |
| F083 | 命令输出结构化展示 | Implemented | TimelineWorkspace tool output and CodeBlock |
| F084 | 内嵌 Diff 查看 | Implemented | DiffViewer used by inspector and gallery |
| F085 | Raw JSON 脱敏查看 | Implemented | EventInspectorPanel raw tab with redaction |
| F086 | 事件状态双编码 | Implemented | timeline status dot and status label |
| F087 | 选中事件持久联动 | Implemented | App selectedEvent shared by views and Inspector |
| F088 | 检查器侧栏折叠 | Implemented | App inspectorOpen and responsive Drawer |
| F089 | 检查器宽度拖拽 | Implemented | App inspector resizer and inspectorWidth preference |
| F090 | 侧栏宽度拖拽 | Implemented | SessionSidebar width/onWidthChange contract |
| F091 | 会话列表排序与计数 | Implemented | IndexStore list_sessions and SessionSidebar counts |
| F092 | 活动会话状态刷新 | Implemented | ArchiveUpdateBatch updates active/indexing state |
| F093 | 来源错误可见 | Implemented | diagnostics last_error rendered as alert |
| F094 | 批量刷新操作 | Implemented | App handleRefresh refetches state/detail/stats |
| F095 | 项目树选中筛选 | Implemented | SessionSidebar selectedProjectId filters session rows |
| F096 | 会话空态引导 | Implemented | cold start and no matching sessions states |
| F097 | 后端离线安全提示 | Implemented | App local backend required state with sample preview opt-in |
| F098 | 本地采样预览 | Implemented | explicit sampleMode uses sanitized in-memory fixture |
| F099 | 响应式桌面布局 | Implemented | App compactWindow and responsive Drawer layout |
| F100 | 只读本地状态栏 | Implemented | App status bar links source diagnostics and counts |
