# 创新矩阵 I001-I050

本文件是 v0.1.2 的验收账本。状态只表示当前仓库中可追溯的实现或测试证据，不把规划项写成已完成。

覆盖范围：工程与交互创新

| ID | 验收主题 | 状态 | 证据或下一步 |
| --- | --- | --- | --- |
| I001 | 工程与交互创新：001 | Implemented | Canonical Event Model 跨层复用 |
| I002 | 工程与交互创新：002 | Implemented | 源文件唯一事实来源 |
| I003 | 工程与交互创新：003 | Implemented | 偏移量增量读取 |
| I004 | 工程与交互创新：004 | Implemented | 未知事件不阻断读取 |
| I005 | 工程与交互创新：005 | Implemented | 脱敏预览票据 |
| I006 | 工程与交互创新：006 | Implemented | WAL 读写分离 |
| I007 | 工程与交互创新：007 | Implemented | 二维时间线优先 |
| I008 | 工程与交互创新：008 | Implemented | 项目路径稳定 ID |
| I009 | 工程与交互创新：009 | Implemented | 来源扫描警告可见 |
| I010 | 工程与交互创新：010 | Implemented | 低数据量空态与错误态 |
| I011 | 长会话虚拟化与分段读取 | Implemented | 事件上限提升到 2000，Timeline 使用虚拟列表，超长 raw 仍懒加载 |
| I012 | 事实与推断边界 | Implemented | Flow/Waterfall 明确 ordinal 推断和未知时间跨度，不伪造耗时 |
| I013 | 事件驱动文件提取 | Implemented | patch、command、summary 多来源提取并去重，来源仍可回跳 |
| I014 | 诊断状态与视图联动 | Implemented | 图表节点通过 event id 定位右侧 Inspector |
| I015 | 项目偏好与索引隔离 | Implemented | projectGrouping 使用 localStorage key，不写入 CODEX_HOME；测试覆盖 round-trip |
| I016 | 归档更新竞态保护 | Implemented | SessionSidebar archiveRevisionRef 丢弃过期加载结果 |
| I017 | 诊断扫描缓存 | Implemented | Tauri Backend cached_source_diagnostics 按 epoch 复用只读扫描 |
| I018 | 来源位置可回溯 | Implemented | CanonicalEvent 保存 source.file、line、byte_offset 并由 Inspector 展示 |
| I019 | 兼容性分层降级 | Implemented | Supported/Partial/Unknown/ParseError/Unsupported 保留并可筛选 |
| I020 | 无时间戳诚实降级 | Implemented | Waterfall 使用 ordinal-only 标识，不伪造毫秒耗时 |
| I021 | 流程边界推断标识 | Implemented | FlowGraphView 对 ordinal gap 标注 inferred edge |
| I022 | 文件变更多来源去重 | Implemented | FileChangesView 合并 patch、command、summary 并去重 |
| I023 | 错误事件不阻断批次 | Implemented | 解析错误变成 parse_error event，隔离测试覆盖 |
| I024 | 原始记录延迟脱敏 | Implemented | raw tab 单事件请求并在 client/Redactor 层处理 |
| I025 | 只读源扫描诊断 | Implemented | discover_sources 对 symlink/不可读目录记录 warning 后继续 |
| I026 | 增量游标可恢复读取 | Implemented | watcher 保存 source.file/source.line/source.byte_offset，重启后从游标继续 |
| I027 | 归档与活动统一时间线 | Implemented | sessions 与 archived_sessions 进入同一 CanonicalEvent 索引 |
| I028 | 压缩日志透明降级 | Implemented | Zstd 解码失败只产生文件警告，不伪装为空会话 |
| I029 | 调用链状态双编码 | Implemented | 事件状态同时使用颜色和符号，Inspector 展示 status |
| I030 | 跨层契约守卫 | Implemented | verify-contracts.mjs 校验 IPC、CSS Token 和 TS 模块 |
| I031 | 索引可重建而源唯一 | Implemented | SQLite rebuild_reset 后从只读 rollout 重建 |
| I032 | 实时索引竞态保护 | Implemented | archiveRevisionRef 避免旧请求覆盖新 SSE 状态 |
| I033 | 多端同一模型 | Implemented | CanonicalEvent 在 Rust、Tauri、HTTP、Web 共享 serde 契约 |
| I034 | 空态指导数据源 | Implemented | 无后端或无目录时显示本地只读引导和选择目录动作 |
| I035 | 长会话事件分块 | Implemented | parse_rollout_incremental_chunked 分块回调，前端虚拟化渲染 |
| I036 | 未知 Token 独立统计 | Implemented | StatsOverview unknown_token_sessions 不把缺失值当 0 |
| I037 | 项目 ID 抗同名冲突 | Implemented | 规范化路径哈希并区分空路径与 literal Unclassified |
| I038 | 脱敏导出二次确认 | Implemented | preview 返回 warnings/content，confirm 才允许写出 |
| I039 | 来源诊断按需扫描 | Implemented | diagnostics 不打开 rollout 内容，只读取元数据和索引计数 |
| I040 | 组件画廊可交互验收 | Implemented | ComponentGallery 对公共控件提供状态和事件预览 |
| I041 | 事件视图统一跳转协议 | Implemented | 所有二维视图通过 event id 回到同一 Inspector |
| I042 | 归档监听的节流刷新 | Implemented | SessionSidebar 450ms throttle 减少实时列表抖动 |
| I043 | 冷启动选择目录而非伪造空数据 | Implemented | 无目录时显示选择动作，sample fixture 需显式进入 |
| I044 | 路径显示与脱敏分离 | Implemented | 内部 project_id 使用规范化路径哈希，展示路径仍经 safe_path_display |
| I045 | 原始源唯一事实约束 | Implemented | SQLite 仅保存可重建索引，rollout source positions 始终保留 |
| I046 | 多传输端同语义错误 | Implemented | HTTP/Tauri client 都映射同一 AppDiagnostics 与 CoreError |
| I047 | 压缩与普通日志统一解析器 | Implemented | parse_internal_chunked 根据扩展选择 BufReader 或 zstd decoder |
| I048 | 状态栏数据源入口 | Implemented | StatusBar 点击直接打开设置诊断页 |
| I049 | 可读性与性能平衡的 raw 懒加载 | Implemented | 摘要事件先渲染，原始内容按事件请求 |
| I050 | 矩阵证据反虚报 | Implemented | checkable matrix rows require concrete path and test/guard evidence |

## I011-I050 逐项验收字段

以下字段把每条创新绑定到真实记录字段、实现机制、用户路径和独立验收命令。

| ID | 解决的问题 | 真实数据字段 | 机制与事实/推断边界 | 用户操作路径 | 独立验收标准 |
| --- | --- | --- | --- | --- | --- |
| I011 | 长会话首屏阻塞 | `event ordinal、session_id、source.byte_offset` | 分段请求与虚拟列表；事实为事件记录，分段边界为实现策略 | 打开长会话并滚动时间线 | Vitest timeline/contract tests pass |
| I012 | 图表把未知时间当成耗时 | `timestamp、ordinal、event kind` | 有 timestamp 才计算跨度，否则标注 ordinal-only；推断仅限边界 | 打开 Waterfall 视图 | visualizations tests assert no fabricated duration |
| I013 | 文件变更来源分散 | `patch、command、summary、event id` | 多来源提取后按路径去重；路径事实来自记录 | 打开 Files 视图点击文件 | visualizations tests cover dedupe and event link |
| I014 | 诊断与图表脱节 | `event_id、source.file、source.line` | 图表节点保存 event id，Inspector 再读原事件；跳转是 UI 关系 | 点击任意图表节点 | timeline-inspector tests locate event |
| I015 | 重建索引覆盖用户偏好 | `project_id、localStorage key` | 偏好写应用存储，索引只读源数据；路径 hash 是稳定标识 | 双击项目重命名并刷新 | project-grouping tests round-trip preference |
| I016 | 归档响应覆盖新选择 | `archive revision、session id` | 引用 revision 丢弃过期响应；竞态判断是推断控制 | 快速切换归档项目 | sessions-search tests cover stale response guard |
| I017 | 诊断重复扫描影响启动 | `source root、epoch` | 按 epoch 缓存只读诊断；缓存不是源事实 | 打开设置诊断页两次 | Rust desktop IPC diagnostics tests pass |
| I018 | 用户无法定位原始证据 | `source.file、source.line、source.byte_offset` | CanonicalEvent 原样保留位置，展示只做脱敏 | 在 Inspector 查看来源 | parser/index tests assert source positions |
| I019 | 新事件格式导致整批失败 | `record type、raw、extensions` | 未知格式降级为 Unknown/Partial/ParseError，raw 保留事实 | 筛选兼容性状态 | parser compatibility tests pass |
| I020 | 缺时间戳被误导成毫秒 | `timestamp、ordinal` | 无 timestamp 显示 ordinal-only，不生成时间值 | 打开无时间 Waterfall | visualizations tests assert ordinal label |
| I021 | 流程连线被误读为因果 | `event ordinal、turn_id` | ordinal gap 仅标 inferred edge，不宣称因果 | 打开 Flow 视图 | visualizations tests assert inferred marker |
| I022 | 同一文件重复出现 | `file path、event id、change kind` | 聚合并去重，保留来源 event ids | 查看 Files 视图 | visualizations tests assert unique paths |
| I023 | 坏行中断后续事件 | `line number、raw line、parse error` | 单行错误变 parse_error event，后续继续读 | 导入含坏行 fixture | parser tests assert later events remain |
| I024 | Raw 载荷首屏过重 | `event id、raw JSON` | 摘要先渲染，Raw tab 按事件请求并脱敏 | 打开 Raw JSON tab | timeline-inspector tests cover lazy request |
| I025 | 坏链接阻断目录扫描 | `source path、warning reason` | 扫描器隔离坏链接并记录 warning，其他目录继续 | 运行 source diagnostics | discovery tests assert warning and continuation |
| I026 | 实时追尾重启后重复或丢失 | `source.file、line、byte_offset、digest` | 游标和前缀 digest 恢复追尾 | 重启 watcher 后追加事件 | watcher tests cover resume/truncate |
| I027 | 活动与归档分裂 | `sessions、archived_sessions、session_id` | 两类源进入同一 CanonicalEvent 索引 | 切换归档过滤 | discovery/index tests assert both roots |
| I028 | 压缩日志失败伪装空会话 | `.jsonl.zst、decode error` | 解压错误产生文件诊断，不返回空成功 | 导入损坏 zstd fixture | parser/discovery tests assert error visibility |
| I029 | 状态仅靠颜色难以识别 | `event status、retry/error kind` | 颜色与符号双编码，状态事实来自事件 | 查看错误事件 | UI guard and timeline tests pass |
| I030 | 多端契约漂移 | `IPC command、HTTP route、CanonicalEvent` | 契约守卫扫描 Rust/Tauri/HTTP/TS 名称 | 运行 contract guard | verify-contracts.mjs passes |
| I031 | 索引被当成唯一事实 | `rollout source、SQLite row` | rebuild_reset 后从 rollout 重建，源位置保留 | 执行 rebuild index | index tests pass |
| I032 | 实时请求旧结果覆盖新状态 | `archive revision、request id` | revision guard 丢弃旧请求；这是并发保护推断 | 快速刷新会话列表 | sessions tests pass |
| I033 | 桌面与 Web 语义不一致 | `CanonicalEvent serde fields` | Rust、Tauri、HTTP、Web 共用字段契约 | 切换传输端查看同事件 | contract tests pass |
| I034 | 无数据时误显示空成功 | `source diagnostics、error kind` | 无源时明确引导选择目录，不伪造 sample 数据 | 首次启动无 CODEX_HOME | App tests assert empty/source state |
| I035 | 单次解析占满内存 | `rollout bytes、chunk size` | chunked callback 逐块提交，UI 虚拟化 | 导入长 rollout | parser/index tests pass |
| I036 | 缺 Token 被算作零 | `token usage fields、unknown count` | 缺失值独立统计 unknown，不替换为 0 | 打开统计面板 | analytics tests assert unknown bucket |
| I037 | 同名项目合并 | `normalized cwd、project_id` | 规范化路径 hash 区分同名路径 | 查看项目树 | project-grouping tests assert distinct ids |
| I038 | 导出绕过脱敏确认 | `redacted preview、confirm token` | 先返回预览和 warning，confirm 后才能写文件 | 打开 Export 预览并确认 | export tests assert confirmation gate |
| I039 | 诊断扫描读入全部正文 | `source metadata、index counts` | 诊断只读元数据和索引计数，不打开 rollout 正文 | 打开诊断中心 | diagnostics tests assert bounded scan |
| I040 | 组件无法独立验收 | `component props、states` | Gallery 用真实 props 展示状态和事件 | 打开 Component Gallery | components test renders C043-C100 |
| I041 | 不同图表无法互相定位 | `event_id` | 所有派生视图输出同一 event id | 从图表点击 Inspector | visualizations UI tests pass |
| I042 | 监听刷新造成列表抖动 | `watcher event、revision、throttle` | 450ms 节流合并刷新；节流是交互策略 | 开启实时监听 | sessions tests cover refresh sequencing |
| I043 | 冷启动用假数据掩盖无源 | `source status、sample flag` | 无目录显示选择动作，sample 必须显式启用 | 无源启动应用 | App tests assert no implicit sample |
| I044 | 内部路径与外部展示混用 | `normalized path、safe_path_display` | project_id 只存稳定 hash，展示与导出走 redactor | 查看项目路径和导出 | redaction tests pass |
| I045 | 索引修改后源不可追溯 | `source.file、line、byte_offset` | 索引行保留源坐标，源 rollout 是唯一事实 | 查看事件来源 | index/parser tests assert coordinates |
| I046 | 错误在不同传输端变形 | `CoreError、AppDiagnostics` | HTTP/Tauri 映射同一错误语义 | 在两端触发诊断错误 | IPC/HTTP tests pass |
| I047 | 普通与压缩日志走不同语义 | `extension、decoder、record` | 同一 parser pipeline 根据扩展选择 reader | 导入 jsonl 和 zstd | parser tests cover both readers |
| I048 | 状态栏无法进入诊断 | `source state、counts` | 状态栏是诊断页入口并展示只读状态 | 点击底部状态栏 | App test asserts settings navigation |
| I049 | Raw 可读性与性能冲突 | `summary、raw、event id` | 摘要先显示，raw 按需读取且脱敏 | 切换 Raw tab | timeline tests cover lazy raw |
| I050 | 矩阵容易出现虚假完成 | `file path、symbol、test command` | 每行要求具体路径和守卫/测试证据；状态不替代运行结果 | 审阅矩阵并执行 guards | npm run check and contract guard pass |
