# agent会话展示架构

## v0.1 实际运行边界

当前可运行版本使用 Node.js 20 原生模块提供只读 Codex JSONL Reader、本地 HTTP API 和动画 Web shell。它会读取 `session_index.jsonl` 快速生成会话列表，再扫描可读取的 `.jsonl` Rollout 生成规范化事件。`.jsonl.zst` 会被发现并标记为暂不支持，当前没有解压、SQLite 持久化索引或文件系统 watcher。下方 Rust Core、增量索引和桌面进程是后续版本的目标架构。

## 分层设计

```mermaid
flowchart TB
    subgraph Codex[Codex 本地数据]
        R[rollout JSONL]
        Z[rollout JSONL.Zstandard]
        I[session_index.jsonl]
        S[state_5.sqlite]
        H[thread_history SQLite]
    end

    subgraph Core[Rust Core]
        D[Source Detector]
        P[Versioned Codex Parser]
        N[Canonical Event Model]
        X[Incremental Indexer]
        W[Realtime Watcher]
        E[Event Bus]
        U[Redaction and Export]
    end

    subgraph UI[Shared UI]
        T[Animated Timeline]
        G[Agent Graph]
        V[Optional 3D View]
        M[Metrics and Search]
    end

    R --> D
    Z --> D
    I --> D
    S --> D
    H --> D
    D --> P
    P --> N
    N --> X
    N --> W
    W --> E
    E --> T
    E --> G
    E --> V
    X --> M
    N --> U
```

## 数据事实来源

rollout JSONL 和 JSONL.Zstandard 是事件事实来源。SQLite 主要用于快速列表、过滤、回合状态和元数据补充。SQLite schema 发生变化时，应用仍然可以通过 rollout 文件重建索引。

## 实时管线

1. 监听 Codex 会话目录
2. 发现新文件或文件长度变化
3. 从已保存的 byte offset 继续读取
4. 暂存不完整的 JSON 行
5. 通过 Codex Parser Adapter 产生 canonical event
6. 原子写入索引和定位信息
7. 通过 Event Bus 推送到桌面或本地 Web UI
8. UI 只追加可见事件，超长历史使用虚拟列表

## 视图约束

2D 时间线是默认视图，负责高密度信息阅读。Agent 图用于关系和状态转移。3D 视图只消费 canonical event，不参与数据解析和索引，缺少 WebGL 时可以自动降级。

## 进程边界

- `agent-core` 负责读取、解析、索引和监听
- `agent-desktop` 负责 Tauri IPC、窗口和更新
- `agent-web` 负责浏览器端渲染
- `agent-cli` 负责扫描、查询、导出和诊断

## 安全边界

- 不上传原始会话
- 默认隐藏账号 ID、绝对路径、Git remote、系统指令和敏感参数
- 原始记录作为不可信文本渲染，不执行其中的命令
- 导出使用显式脱敏模式
- 应用更新和解析器更新都需要校验签名或校验和
