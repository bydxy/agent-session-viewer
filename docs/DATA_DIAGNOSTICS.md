# 数据诊断与兼容性账本

## 当前可观测信号

- `CODEX_HOME` 是否存在且为非符号链接目录。
- `sessions` 与 `archived_sessions` 是否存在，以及分别发现多少 rollout 文件。
- `session_index.jsonl`、`state_5.sqlite` 是否存在。
- 单行解析错误、未知事件和索引事件数量。
- 发现阶段的相对路径警告，不读取或修改源文件内容。

## 数据契约

`DiscoveryReport` 负责源树元数据，`CanonicalEvent` 负责跨层事件，`AppDiagnostics` 负责应用状态。SQLite 只用于加速查询，源 rollout 仍是唯一事实来源。

桌面端通过 `AppStateDto.diagnostics` 提供相同数据，CLI 本地 HTTP 服务另提供只读 `GET /api/diagnostics`。该接口只读取索引和源目录元数据，不修改 `CODEX_HOME`。

## 兼容状态

`Supported`、`Partial`、`Unknown`、`ParseError` 与 `Unsupported` 都会进入统一模型。未知字段保留在 `raw` 与 `extensions`，单行坏记录转换为 `parse_error` 并继续读取。

## 当前边界

真实用户目录的大规模扫描、Tauri 安装包安装后的真实窗口和跨版本 Codex 新事件仍需在发布验收环境补测。本地 fixture、Rust workspace、前端类型检查、Tauri release 打包和仓库守卫已经覆盖。
