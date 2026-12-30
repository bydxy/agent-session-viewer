# Codex 兼容性策略

## 支持范围

首个版本只支持 Codex 本地会话。产品显示名称使用“agent会话展示”，英文项目名使用 `agent-session-viewer`。

当前解析目标包括：

- `session_meta`
- `event_msg`
- `response_item`
- `token_usage_record`
- `turn_context`
- `world_state`
- 子 Agent 和工具调用相关记录

v0.1 只流式读取 UTF-8 JSONL。`.jsonl.zst` 会被发现并标记为 `Unsupported`，不会尝试解压。Zstandard 解码、版本矩阵和 parser version 持久化属于后续里程碑。

## 解析优先级

```text
rollout JSONL / JSONL.Zstandard (JSONL only in v0.1)
        ↓
Codex Parser Adapter
        ↓
Canonical Event Model
        ↓
SQLite 可重建索引
```

`session_index.jsonl`、`state_5.sqlite` 和 `thread_history` 只用于加速列表、补充元数据和建立父子关系。它们不作为唯一事实来源。

## 版本识别

每个会话保存：

- Codex CLI 或 Desktop 版本
- session format hints
- parser version
- source file
- source ordinal
- byte offset
- 兼容性状态

界面状态分为：

- Supported
- Partial
- New format detected
- Unsupported
- Parse error

## 向前兼容规则

- 未知顶层类型保留原始 JSON
- 未知 payload type 显示为 Unknown Event
- 单行解析失败不会阻断后续事件
- 新字段进入扩展字段，不覆盖已有字段
- 解析器不得依赖固定 SQLite 表结构
- 关键字段缺失时展示诊断信息

## 更新机制

应用更新和解析器更新分开：

1. 应用更新提供新的桌面程序、CLI 和界面
2. 解析器更新适配新的 Codex 文件格式
3. 更新包通过 GitHub Releases 发布
4. 客户端校验版本、校验和和签名
5. 索引保留，必要时执行增量重建
6. 更新失败时回滚到上一版本

## 测试策略

每次 Codex 版本变化都应该新增脱敏 fixture，并覆盖：

- 空文件
- 半写入文件
- 损坏 JSON 行
- Zstandard 文件
- 未知事件
- 子 Agent 分支
- Token 记录变化
- 上下文压缩
- 文件变化和命令输出
