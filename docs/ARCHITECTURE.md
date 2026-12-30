# 系统架构规范（Architecture Specification）

本文档定义 **Agent Session Viewer（agent会话展示）** 的目标技术架构、目录结构、模块边界、数据模型、前后端通信契约及跨层约束。本阶段仅作为架构规范基线，任何业务实现必须严格遵守本文档边界。

---

## 1. 核心技术路线

| 层级 | 选型 | 选定原因与职责约束 |
| --- | --- | --- |
| 核心引擎 | **Rust + Tokio** | 负责文件发现、流式解析、异步监听、增量索引与导出脱敏；保证低内存与高吞吐 |
| 本地索引 | **SQLite + FTS5** | 作为加速查询与全文检索的可重建索引层，严禁作为唯一事实来源 |
| 桌面宿主 | **Tauri 2** | 提供轻量级原生窗口、系统集成与安全 Capability 隔离，仅作薄宿主层 |
| 前端界面 | **React + TypeScript + Vite** | 构建高密度 2D 时间线（默认视图）、检查器、Diff/Code 视图及可插拔 3D 渲染壳 |

---

## 2. 项目目录结构规范

```text
agent-session-viewer/
├── AGENTS.md                        # Codex 通用行为规范与上下文索引
├── GEMINI.md                        # Gemini 调度、架构与验收规范索引
├── README.md / README.zh-CN.md      # 中英文项目主页
├── Cargo.toml                       # Rust Workspace 定义（阶段 2 起建立）
├── package.json                     # 前端工作区与检查脚本（阶段 4 起扩展）
├── crates/
│   ├── agent-core/                  # 核心引擎 crate（严禁依赖 UI/Tauri）
│   │   └── src/
│   │       ├── discovery.rs         # CODEX_HOME 探测与源文件枚举
│   │       ├── model.rs             # Canonical Event Model 与会话摘要结构
│   │       ├── parser/              # 版本化 Codex JSONL / Zstd 流式解析器
│   │       ├── index/               # SQLite Schema、FTS5、增量偏移状态管理
│   │       ├── watcher.rs           # 文件监听、半行缓冲与轮转/截断恢复
│   │       ├── redact.rs            # 脱敏策略引擎
│   │       └── export.rs            # JSON / Markdown 脱敏导出
│   └── agent-cli/                   # `agent` CLI 薄包装（复用 agent-core）
├── apps/
│   ├── desktop/                     # Tauri 2 桌面宿主（src-tauri/，Capabilities、IPC、Window）
│   └── web/                         # React + TypeScript + Vite 应用入口（桌面与本地 Web 共用）
├── packages/
│   └── ui/                          # 共享 UI：Design Tokens CSS、基础组件、2D 时间线、可选 3D 壳
├── fixtures/
│   └── sanitized/                   # 人工脱敏 Codex 测试样例（按 CLI/Desktop 版本组织）
├── tests/                           # 跨层集成测试、Playwright UI/视觉测试、压测脚本
├── docs/                            # 全部工程规范、设计系统与决策文档
└── scripts/                         # 仓库检查、静态守卫与构建辅助脚本
```

**边界铁律**：`crates/agent-core` 不得依赖 `tauri`、Web 框架或任何界面状态；`apps/desktop` 与 `apps/web` 不得在 TypeScript 中直接解析 Codex 原始文件。

---

## 3. 整体数据流架构

```mermaid
flowchart LR
    subgraph Sources["Codex 本地数据（绝对只读）"]
        R["sessions/**/*.jsonl / .jsonl.zst"]
        I["session_index.jsonl"]
        S["state_5.sqlite / thread_history"]
    end

    subgraph Core["crates/agent-core (Rust + Tokio)"]
        D["Source Discovery"]
        P["Versioned Streaming Parser"]
        M["Canonical Event Model"]
        X["SQLite + FTS5 Rebuildable Index"]
        W["File Watcher & Offset Tracker"]
        B["Bounded Event Bus"]
        E["Redaction & Exporter"]
    end

    subgraph Clients["薄宿主与共享界面"]
        T["apps/desktop (Tauri 2 IPC/Events)"]
        WB["apps/web (React + TS + Vite)"]
        C["crates/agent-cli"]
    end

    R --> D
    I --> D
    S --> D
    D --> P
    P --> M
    M --> X
    M --> W
    W --> B
    B --> T
    M --> E
    X --> T
    X --> C
    T --> WB
```

---

## 4. 模块职责与硬性边界

1. **`discovery`**：定位 `CODEX_HOME`（优先读取显式配置或环境变量 `CODEX_HOME`，回退 `~/.codex`）。只读扫描 `sessions/**/*.jsonl`、`.jsonl.zst`、可选 `session_index.jsonl`，以及可选只读元数据提示文件（`state_5.sqlite` / `thread_history`，其 Schema 漂移绝不阻断 rollout 主流读取），不打开非会话私有文件。
2. **`parser`**：流式逐行读取 UTF-8 JSONL 与 Zstd 压缩流。单行损坏产生 `parse_error` 事件而不中断后续读取；未知顶层记录和未知 `payload.type` 保留完整 `raw` 与 `extensions` 并标记兼容状态。
3. **`index`**：维护本地可重建 SQLite 数据库（与 Codex 自带 SQLite 物理隔离）。`rollout` 文件永远是唯一事实来源；删除本地索引库后重新扫描必须可 100% 恢复状态。
4. **`watcher`**：基于文件系统事件 + 防抖调度，依据文件身份与已持久化 `byte_offset` 增量读取，内置不完整尾行缓冲、截断/轮转探测与回退重扫机制。
5. **`redact` & `export`**：仅在内存展示裁剪与用户显式触发导出时执行脱敏，绝不回写源数据。
6. **`apps/desktop`（Tauri 2）**：管理单实例锁、原生窗口（macOS `HiddenInset` 交通灯对齐；Windows 无边框自绘标题栏按钮；Linux 系统边框或统一关闭按钮）、IPC 鉴权与资源清理。
7. **`packages/ui`**：严格消费后端返回的展示模型与 Canonical Event Model。**2D 时间线为默认主视图**；3D 视图作为可替换子模块挂载，只消费标准事件流，无 WebGL 时自动回退到 2D 视图。

---

## 5. Canonical Event Model 规范

桌面、CLI 与 Web 共用同一 Canonical Event 契约（Rust 与 TypeScript 类型保持 1:1 映射）：

```rust
pub struct SourceLocation {
    pub file: String,        // 相对或脱敏后的文件名标识（对外响应不含本机绝对路径）
    pub line: u64,           // 1-indexed 行号
    pub byte_offset: u64,    // 字节起始偏移
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompatibilityStatus {
    Supported,
    Partial,
    Unknown,
    ParseError,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventStatus {
    Neutral,
    Running,
    Success,
    Retry,
    Error,
}

pub struct CanonicalEvent {
    pub id: String,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub ordinal: u64,
    pub timestamp: Option<String>, // RFC 3339 / ISO 8601
    pub kind: String,              // 例如 session_meta / event_msg / response_item / parse_error / unsupported_source
    pub record_type: Option<String>,
    pub payload_type: Option<String>,
    pub actor: String,             // user / assistant / tool / system
    pub status: EventStatus,       // neutral / running / success / retry / error
    pub tool_name: Option<String>,
    pub summary: String,           // 列表/时间线紧凑摘要（受长度上限保护）
    pub source: SourceLocation,
    pub compatibility: CompatibilityStatus,
    pub compatibility_reason: Option<String>,
    pub data: serde_json::Value,       // 规范化或透传载荷
    pub extensions: serde_json::Value, // 未识别的新增扩展字段键值对
    pub raw: serde_json::Value,        // 原始记录（返回界面前经脱敏）
}
```

**不可变规则**：
- `kind: "parse_error"` 对应兼容状态 `parse-error`（JSON 序列化为 kebab-case）；
- 所有增量读取必须附带并持久化 `source.line` 与 `source.byte_offset`；
- 新出现的 Codex 字段若暂无语义映射，必须保留在 `raw` / `data` / `extensions` 中。

---

## 6. 前后端通信与 API 接口规范

### 6.1 通信方式选择
- **桌面端**：通过 Tauri 2 Typed Commands（请求-响应）和 Tauri Events（实时增量推送）通信；**不开启多余的本地明文 HTTP 监听端口**（本地 Web 模式仅作为独立开发/CLI 显式开启能力）。
- **版本冻结**：所有 IPC Command 名称、参数 DTO、返回 DTO 与 Event Payload 均属于公共接口，修改前必须由架构负责人（Gemini）批准并同步更新前后端类型定义。

### 6.2 核心 IPC / API 契约（冻结草案）

| 接口名 | 方向 | 用途 | 约束 |
| --- | --- | --- | --- |
| `get_app_state` | Invoke | 获取版本、平台、当前 `codex_home`、索引进度、诊断摘要 | 只读；路径展示脱敏 |
| `list_sessions` | Invoke | 分页/筛选会话列表（`query`, `filter`, `limit`, `cursor`） | 默认分页 `limit <= 200`，仅返回摘要不带全量 `events` |
| `get_session_detail` | Invoke | 获取会话元信息与分页事件（`session_id`, `offset`, `limit`） | 长会话按页/窗口拉取，禁止单次返回数万条完整 `raw` JSON |
| `get_event_raw` | Invoke | 按需读取单条事件的完整脱敏 `raw` JSON | 懒加载，减少列表内存占用 |
| `search_sessions` | Invoke | 基于 SQLite FTS5 检索会话与事件，并按偏移回读命中片段 | 支持 `Abort` / 请求序号防乱序覆盖 |
| `select_codex_home` | Invoke | 打开系统目录选择器切换只读目录 | 必须经用户显式操作 |
| `rebuild_index` | Invoke | 删除并从源 rollout 重建 SQLite 索引 | 异步后台执行，通过进度事件汇报 |
| `preview_export` / `export_session` | Invoke | 生成脱敏预览并导出 JSON / Markdown | 导出前必须经过 `redact` 与预览确认 |
| `archive://updated` | Event | 通知前端索引进度、新增会话或某会话新增事件偏移 | 经防抖批处理合并，禁止逐行高频触发重绘 |

---

## 7. SQLite + FTS5 数据库设计规范

本地索引库位于应用数据目录（与 `~/.codex` 物理隔离），并标记 `schema_version` 与 `parser_version`：

1. **核心 PRAGMA 配置**：
   - `journal_mode = WAL`
   - `synchronous = NORMAL`
   - `foreign_keys = ON`
   - `temp_store = MEMORY`
   - `busy_timeout = 5000`
2. **表结构边界**：
   - `file_state`：记录 `file_key`（路径哈希 + 文件系统 inode/file_id）、`size`、`mtime_ns`、`byte_offset`、`last_line`、`parser_version`、`status`。
   - `sessions`：`id`、`title`、`cwd_display`、`model`、`status`、`started_at`、`updated_at`、`event_count`、`tool_calls`、`errors`、`token_total`、`token_input`、`token_output`。
   - `events`：`id`、`session_id`、`ordinal`、`turn_id`、`timestamp`、`kind`、`payload_type`、`actor`、`status`、`tool_name`、`summary`、`line`、`byte_offset`、`compatibility`。
   - `events_fts`（FTS5 虚表）：配置 `content=''`、`detail='none'`（仅存倒排索引词项与文档定位，不重复存储全文与大段 base64），命中后依据 `events(session_id, line, byte_offset)` 局部回读源 rollout 文件片段。
3. **版本升级与故障恢复**：`schema_version` 或 `parser_version` 变更、数据库损坏或文件截断时，允许安全删库或清理对应 `file_state` 并全量/局部重建。

---

## 8. 异步任务与并发规范（Tokio）

- **读写分离**：文件扫描、Zstd 解压与 SQLite 写入运行在专用异步任务或阻塞线程池（`tokio::task::spawn_blocking`），严禁在 Tokio Executor 工作线程执行同步阻塞 IO 或长耗时 CPU 解析。
- **有界通信**：所有后台流水线使用有界通道（`tokio::sync::mpsc::channel(capacity)`），避免慢 UI 消费导致内存无界增长。
- **锁纪律**：严禁在持有 `Mutex` / `RwLock` 期间 `.await`（使用 `std::sync::Mutex` 包裹短临界区并在 `.await` 前释放，或采用 Actor/Channel 消息传递）。
- **取消安全**：所有搜索与加载任务支持取消令牌（`CancellationToken`），前一次未完成的旧搜索在新输入到达时立即丢弃。

---

## 9. 错误处理、日志与依赖管理

- **错误处理**：`crates/agent-core` 使用 `thiserror` 定义显式领域错误枚举，禁止静默吞错或将读取失败当作“空列表”；IPC 层将错误映射为结构化错误码 + 用户可读说明。单行/单文件解析故障隔离到诊断日志与 `parse_error` 事件，不崩溃整个扫描流程。
- **日志管理**：使用 `tracing` + 滚动文件日志；**严禁记录原始会话文本、Token、API Key 或未脱敏的用户目录全路径**；日志级别可通过环境变量调节，默认 `info`。
- **依赖管理**：Rust 与 npm 依赖必须遵循最小化原则并锁定版本（`Cargo.lock`、`package-lock.json`）；引入任何新 crate 或 npm 包前必须说明必要性、体积开销及开源协议（与 MIT 兼容），并在 `docs/DECISIONS.md` 留痕。

---

## 10. 可扩展性设计

- **数据来源扩展**：通过 `SessionSourceAdapter` trait 隔离数据源实现。v0.1 仅实现并启用 `CodexAdapter`；未来接入其他 Agent 数据源时，只需新增 Adapter 并输出同一 `CanonicalEvent`，不得侵入索引层与 UI 层。
- **视图扩展**：前端时间线、Agent 关系图与可选 3D 视图均通过统一只读 Selector 消费 `CanonicalEvent[]`，相互解耦且支持按需动态加载（Dynamic Import）。
