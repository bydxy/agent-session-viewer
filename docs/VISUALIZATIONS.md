# 二维可视化实现说明

当前工作台通过 `React.lazy` 按需加载五个基于 Canonical Event 的二维视图及交互组件画廊。

| 视图 | 输入事实 | 推断规则与交互 | 验证 |
| --- | --- | --- | --- |
| Flow | 事件顺序、ordinal、kind、status | 同时渲染事件节点与连线（`graph.edges`）；ordinal 跳跃渲染为虚线跳序推断边，点击节点或连线均跳转到对应事件 | `visualizations.test.ts`、`visualizations-ui.test.tsx` |
| Swimlanes | actor、ordinal、tool_name | 同 actor 归入同一泳道，支持点击事件跳至时间线与检查器 | `visualizations.test.ts`、`visualizations-ui.test.tsx` |
| Waterfall | tool_name、payload_type、timestamp、status | 仅当自身与下一工具调用均具备有效递增时间戳时计算毫秒跨度，否则保持 `end: null` 并展示 `ordinal only` / `仅序号`，不伪造 `0 ms` | `visualizations.test.ts`、`visualizations-ui.test.tsx` |
| File changes | summary、patch、command、path | 从真实文本提取路径，重复来源去重并支持点击文件路径跳转末次相关事件 | `visualizations.test.ts` |
| Activity | timestamp、status、tool_name | 经严格日期解析校验后按 UTC 日期分组，缺失或非法时间戳归入 `unknown` / `未知`，每格均绑定首个事件 ID 支持点击跳转 | `visualizations.test.ts`、`visualizations-ui.test.tsx` |

所有五个二维视图均严格使用 `--asv-*` Design Tokens 并支持基于真实事件 ID 回跳时间线与 Inspector；无法从源记录确认的耗时、因果关系和日期不会伪造为事实。
