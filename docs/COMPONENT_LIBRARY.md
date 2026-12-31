# 组件库与公共契约

公共组件位于 `packages/ui`，业务组件位于 `apps/web/src/features`。本清单只记录已存在的契约，新增组件需要先补测试和 Token 使用说明。

| 区域 | 组件 | 责任 |
| --- | --- | --- |
| 导航 | `Sidebar`、`Tabs` | 固定分栏、视图切换 |
| 输入 | `Input`、`Select`、`Switch` | 键盘可用的表单控件 |
| 内容 | `List`、`Dialog`、`Button` | 空态、弹窗、操作反馈 |
| 业务 | `SessionSidebar` | 会话分页、项目树、兼容性筛选 |
| 业务 | `TimelineWorkspace` | 二维事件时间线与批量加载 |
| 业务 | `EventInspectorPanel` | 事件、payload、raw 的脱敏查看 |
| 业务 | `AnalyticsDashboard` | 模型、工具、错误与 token 汇总 |
| 业务 | `SettingsPanel` | 目录、重建索引、数据源诊断 |

禁止原生 `<select>`、任意 HTML 注入和生产路径静默吞错。
