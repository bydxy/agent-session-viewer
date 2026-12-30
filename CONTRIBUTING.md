# 贡献指南

感谢你参与 agent会话展示。

## 开始之前

1. 阅读 `README.md`、`docs/ARCHITECTURE.md` 和 `docs/COMPATIBILITY.md`
2. 不要提交真实 Codex 会话
3. 使用 `fixtures/sanitized` 中的脱敏样例
4. 新行为先写失败测试，再实现最小代码

## 提交内容

适合提交的内容包括：

- Codex 格式兼容 fixture
- Reader 和解析器测试
- 实时事件管线改进
- 时间线和 Agent 图交互
- 性能基准
- 文档和安装说明

## Pull Request

请说明：

- 解决的问题
- 影响的模块
- 验证命令和真实结果
- 是否涉及 Codex 格式兼容
- 是否包含隐私或安全影响

## 开发原则

- 保持原始会话只读
- 保留未知字段和来源定位
- 避免把完整会话一次性加载到前端
- UI 动画不能阻塞搜索和滚动
- 任何兼容性判断都要有 fixture 或测试证据
