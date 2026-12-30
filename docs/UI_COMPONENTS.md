# 公共组件规范（UI Components Specification）

本规范定义共享组件库 `packages/ui` 中 **19 个核心公共组件** 的尺寸、颜色 Token、交互与状态矩阵。所有业务页面必须直接组合使用以下组件，禁止私自复制样式或另起炉灶。

---

## 1. 基础表单与操作控件

### 1.1 Button
- **尺寸档位**：
  - `sm`（紧凑/行内/Toolbar）：高 `24px`，水平内距 `8px`，圆角 `--asv-radius-sm`（`6px`），字号 `--asv-text-sm`（`12px`）。
  - `md`（默认）：高 `28px`，水平内距 `12px`，圆角 `--asv-radius-md`（`8px`），字号 `--asv-text-base`（`13px`）。
  - `icon`（纯图标按钮）：`26px × 26px`（Toolbar）或 `24px × 24px`（行内），圆角 `--asv-radius-sm`（`6px`）。
- **变体与状态**：
  - `primary`：默认 `bg: --asv-accent` / `fg: --asv-accent-fg`；悬停 `bg: --asv-accent-hover`；按压 `scale(0.97)`；禁用 `opacity: 0.45, pointer-events: none`。
  - `secondary`：默认 `bg: --asv-bg-control` / `border: 1px solid --asv-border-default` / `fg: --asv-text-primary`；悬停 `bg: --asv-bg-control-hover`。
  - `ghost`：默认透明底 / `fg: --asv-text-secondary`；悬停 `bg: --asv-bg-control` / `fg: --asv-text-primary`。
  - `danger`（不可逆操作如重置索引）：默认 `bg: --asv-status-danger` / `fg: --asv-accent-fg`（或柔和态 `bg: --asv-status-danger-soft`, `fg: --asv-status-danger`）。
  - `focus-visible`：统一 `outline: 2px solid --asv-border-focus; outline-offset: 1px`。
  - `loading`：按钮宽度通过隐藏文字或固定 min-width 保持稳定，禁用点击，左侧显示 `12px` 单色细旋转环（`reduced-motion` 下静止）。

### 1.2 Input
- **尺寸**：单行默认高 `28px`（Toolbar 搜索框 `26px`），水平内距 `9px`，圆角 `--asv-radius-md`（`8px`），字号 `--asv-text-base`（`13px`，搜索框可用 `--asv-text-sm` `12px`）。
- **状态**：
  - 默认：`bg: --asv-bg-surface`，`border: --asv-border-width solid --asv-border-default`，Placeholder `--asv-text-faint`。
  - 悬停：`border-color: --asv-border-strong`。
  - 聚焦：`border-color: --asv-accent`，`box-shadow: 0 0 0 3px var(--asv-accent-soft)`（取消默认双重浏览器 outline）。
  - 错误：`border-color: --asv-status-danger`，下方附 `--asv-text-xs`（`11px`）`--asv-status-danger` 错误提示（可选选中）。
  - 禁用：`bg: --asv-bg-subtle`，`fg: --asv-text-disabled`。
- **交互约束**：支持中文/日文 IME 输入法组合态（`compositionstart`/`compositionend` 期间不触发高频过滤重绘）；前缀支持搜索图标，后缀支持清除按钮或快捷键胶囊（如 `Ctrl+K`）。

### 1.3 Select（自绘单选下拉触发器）
- **铁律**：**全局禁止使用原生 `<select>`**。Select 组件外观为触发按钮 + Dropdown 弹出菜单的组合。
- **尺寸**：高 `28px`（紧凑 `24px`），内距 `0 8px 0 10px`，圆角 `--asv-radius-md`（`8px`），右端固定 `--asv-icon-xs`（`12px`）下拉 chevron（展开时旋转 `180deg`）。
- **状态**：默认 `bg: --asv-bg-surface`, `border: --asv-border-width solid --asv-border-default`；悬停 `bg: --asv-bg-subtle`；展开态 `border-color: --asv-accent`；禁用 `opacity: 0.45`；聚焦外框 `--asv-focus-ring-w solid --asv-accent`。

### 1.4 Dropdown（弹出选择菜单）
- **容器**：宽 `min(max-content, 360px)`（常规 `240px–320px`），最大高 `min(360px, 70vh)`，内部 `padding: 4px`，圆角 `--asv-radius-xl`（`12px`），`bg: --asv-bg-elevated`，阴影 `--asv-shadow-md`。
- **定位**：优先锚点正下方 `4px` 间隙展开；下方空间不足自动翻转至上方（`.up`）；仍不足则取较大一侧并启用内部 `overflow-y: auto` 滚动；菜单内滚动不触发外部关闭。
- **选项行**：高 `30px`（带描述说明行自动撑高 `padding: 6px 8px`），圆角 `--asv-radius-sm`（`6px`），左侧可选 `14px` 对勾列（固定占位宽度防止勾选后文字跳动）。
- **状态与键盘**：悬停/键盘高亮 `bg: --asv-bg-selection`；禁用项 `fg: --asv-text-disabled` 且键盘上下跳过；支持 `ArrowUp/Down`、`Home/End`、`Enter` 确认、`Escape` 优先关闭菜单并将焦点归还触发按钮。

### 1.5 Checkbox
- **尺寸**：控件框 `15px × 15px`，圆角 `--asv-radius-xs`（`4px`），可点击热区通过外层 `<label>` 扩展至行高 `28px` 以上，图文间距 `--asv-space-2`（`8px`）。
- **状态**：
  - 未选中：`bg: --asv-bg-surface`，`border: var(--asv-border-control-w) solid --asv-border-strong`；悬停 `border-color: --asv-text-primary`。
  - 选中/半选（`indeterminate`）：`bg: --asv-accent`，`border-color: --asv-accent`，内部 `--asv-accent-fg`（或 `--asv-switch-thumb`）`10px` 对勾或短横线 SVG。
  - 聚焦：`--asv-focus-ring-w solid --asv-accent`，`outline-offset: 2px`；禁用 `opacity: 0.45`。

### 1.6 Switch
- **尺寸**：轨道 `32px × 18px`（紧凑卡片内 `28px × 16px`），圆角 `--asv-radius-full`（`9999px`）；圆形滑块 `14px × 14px`（紧凑 `12px`），内边距 `--asv-space-0-5`（`2px`）。
- **状态**：
  - 关闭（Off）：轨道 `bg: --asv-border-strong`，滑块 `bg: --asv-switch-thumb` 带 `--asv-shadow-xs`（位于左侧）。
  - 开启（On）：轨道 `bg: --asv-accent`（或中性高对比 `--asv-text-primary`），滑块向右平移 `14px`（紧凑 `12px`）。
  - 规则：**分段二选一或带开关的多段控件，关闭态（Off/Paused）一律放在最左，开启态在最右**。
  - 禁用 `opacity: 0.45`；聚焦围绕轨道外框 `--asv-focus-ring-w`。

### 1.7 Tabs（分段切换器）
- **尺寸**：轨道容器 `padding: var(--asv-space-0-5)`（`2px`），圆角 `--asv-radius-md`（`8px`），`bg: --asv-bg-control`；单个 Tab 选项高 `24px`（紧凑 `20px`），水平内距 `10px`–`--asv-space-3`（`12px`），圆角 `--asv-radius-sm`（`6px`），字号 `--asv-text-sm`（`12px`）。
- **状态**：
  - 选中态：使用独立悬浮 `.thumb`（`bg: --asv-bg-surface`，`box-shadow: --asv-shadow-xs`）沿 X 轴滑动至激活项，文字 `fg: --asv-text-primary`, `weight: 500`。
  - 默认/悬停：默认 `--asv-text-muted`，悬停 `--asv-text-primary`；禁止给未选中的悬停项叠加厚重实心底色与滑块冲突。
  - 键盘：支持 `ArrowLeft/Right` 切换及 `aria-selected`。

---

## 2. 导航与数据容器组件

### 2.1 Sidebar（左侧会话导航栏）
- **尺寸**：默认宽 `260px`（允许拖拽 `220px–360px`），背景 `--asv-bg-canvas`，右侧 `1px solid --asv-border-subtle` 分隔线。
- **结构**：顶部固定搜索框与状态过滤（All / Active / Errors），中间虚拟滚动会话列表，底部固定“Codex Home 只读路径状态与索引状态”。
- **列表项（Session Item）**：垂直内距 `8px 10px`，圆角 `--asv-radius-sm`（`6px`），间隙 `2px`。
  - 默认：透明底；悬停 `bg: --asv-bg-control`；选中 `bg: --asv-bg-surface` + `box-shadow: 0 0 0 1px var(--asv-border-default)`（禁用彩色左竖条）；聚焦内嵌 `--asv-focus-ring-w` 环。
  - 内部层级：左 `7px` 状态圆点（错误使用 `×` 标识）+ 会话标题（`--asv-text-base` `13px`, `--asv-weight-medium` `500`, 单行省略）+ 路径与相对时间/事件数（`--asv-text-xs` `11px`, `--asv-text-muted`, `--asv-num-variant` `tabular-nums`）。

### 2.2 Toolbar（顶部与区域工具条）
- **尺寸**：应用顶部标题栏/主工具条高 `44px`（macOS `48px`）；区域内部工具条高 `36px`，控件统一高度 `26px`（搜索框/分段切换/刷新按钮/导出按钮水平基线对齐）。
- **粘性吸顶**：当滚动发生在其下方时，工具条容器追加底边 hairline `--asv-border-subtle`（不追加厚阴影与高开销实时模糊）。
- **窄窗响应**：空间不足时工具按钮自动退化为仅图标（保留 `aria-label` 与 Tooltip），绝不挤压或遮挡主标题。

### 2.3 List（列表容器与行）
- **容器**：单层白/深灰卡片（`bg: --asv-bg-surface`, `border: 1px solid --asv-border-default`, `border-radius: 10px`），空列表时展示居中 `--asv-text-muted` 引导文案或独立空状态组件。
- **行规范**：默认行高最小 `40px`（紧凑元数据行 `34px`），行间通过 `border-top: 1px solid --asv-border-subtle` 分隔，绝不给每一行包一层独立小卡片。
- **悬停动作**：次要行内操作按钮（如复制、展开更多 `⋯`）默认 `opacity: 0` 占位或隐藏，仅在行 `:hover` / `:focus-within`（触摸屏常显）时显现，不触发布局重排。

### 2.4 Table（密集结构化数据表）
- **场景**：Token 消耗明细、工具耗时统计、索引文件状态诊断表。
- **尺寸与对齐**：表头高 `32px`（`--asv-text-xs` `11px`, `--asv-text-muted`, 黏性固定），数据行高 `36px`（`--asv-text-sm` `12px`）；文本左对齐，数值/耗时/字节偏移严格右对齐并启用 `tabular-nums`；单元格 `padding: 6px 12px`。
- **交互**：支持点击表头排序（仅表头显示单向排序箭头），长表启用横向微滚动条并固定首列关键标识；行悬停 `bg: --asv-bg-subtle`，行间用 `1px solid --asv-border-subtle` 分割。

---

## 3. 弹层与反馈组件

### 3.1 Dialog（模态对话框）
- **尺寸**：默认宽 `min(540px, calc(100vw - 32px))`；复杂表单/导出脱敏预览宽 `min(720px, calc(100vw - 48px))`，最大高 `calc(100vh - 64px)`，圆角 `14px`，阴影 `--asv-shadow-lg`。
- **结构（三段式固定头尾）**：
  - `.dialog-head`（高 `48px`，底边框 `1px`，左标题 `14px weight: 600` + 右关闭图标 `×`）
  - `.dialog-body`（唯一滚动区域，`padding: 16px 20px`，预留滚动条空间）
  - `.dialog-foot`（高 `52px`，顶边框 `1px`，左侧风险提示/状态，右侧操作按钮，主行动在最右）
- **焦点与遮罩**：遮罩使用 `--asv-bg-scrim`（禁全屏 blur）；打开时锁定内部焦点（Focus Trap），按 `Escape`（若无内部弹出菜单优先拦截）关闭，关闭后焦点归还触发按钮。

### 3.2 Drawer（侧滑检查器/临时面板）
- **尺寸**：右侧检查器抽屉宽 `280px–420px`（默认 `320px`；窄窗下覆盖为 `min(380px, 90vw)`），左侧带 `var(--asv-border-width) solid var(--asv-border-default)` 边界与 `--asv-shadow-md`（浮动模式）。
- **交互**：宽屏桌面作为常驻可折叠第三栏（无遮罩），窄窗作为滑入浮层（带轻量遮罩），进出时长 `var(--asv-duration-panel)`（`220ms`）`--asv-ease-out`。

### 3.3 Tooltip（悬停提示）
- **触发**：指针停留 `350ms` 或键盘 `:focus-visible` 立即触发；同一时刻全屏**最多仅允许显示 1 个 Tooltip**（显示自定义 Tooltip 时临时屏蔽浏览器原生 `title`）。
- **样式**：最大宽 `340px`，`padding: 6px 10px`，圆角 `--asv-radius-md`（`8px`），`bg: --asv-bg-elevated`（或反色高对比 `--asv-text-primary` 底配 `--asv-bg-surface` 字），`--asv-text-sm`（`12px`），阴影 `--asv-shadow-md`，`pointer-events: none`。
- **动效**：`var(--asv-duration-fast)`（`120ms`）淡入 + `2px` 轻偏移（不从 0 缩放突现）。

### 3.4 Toast（轻量非阻塞反馈）
- **位置与尺寸**：默认固定在主工作区底部居中（距底 `16px`），最大宽 `min(480px, calc(100vw - 32px))`，单行紧凑高 `30px`（圆角 `--asv-radius-lg` `10px`），多行上限 6 行。
- **行为**：
  - 普通成功/通知消息：`pointer-events: none`（不遮挡下方按钮点击），`2.6s` 后自动淡出。
  - 错误/警告 Toast：`pointer-events: auto` 与 `user-select: text`（允许用户选中复制报错文本），支持手动关闭或“查看详情”链接按钮。

---

## 4. 核心业务专有组件

### 4.1 Timeline（2D 事件时间线）
- **结构**：垂直时间轴主视图，采用虚拟列表挂载可见节点；左侧 `24px` 轨道绘制 `1px solid --asv-border-default` 连线与 `9px` 节点圆点（成功实心绿、进行中蓝环、警告琥珀、错误红框内含 `×` 标识）。
- **事件卡片**：卡片间 `8px` 垂直间距，容器 `bg: --asv-bg-surface`、`border: 1px solid --asv-border-default`、`radius: 10px`、`padding: 10px 14px`；**禁止彩色左边框条**。
- **内容分层**：
  - 顶行：角色标签（`user`/`assistant`/`tool`）+ 事件类型/工具名徽章（最多 2 个中性胶囊）+ 右侧等宽时间与 `#ordinal` 序号。
  - 中段：高可读性紧凑摘要（`13px`, `line-height: 1.5`, 支持长文 3 行截断点击展开）。
  - 底层（按需展开）：展开按钮切换内嵌 `Code Block` / `Diff Viewer` / 脱敏 `Raw JSON` 检查器。
- **选中态**：激活选中卡片边框切换为 `--asv-accent` + `--asv-bg-selection` 微弱底色，同时右侧 Inspector 联动更新来源定位 `source { file, line, byte_offset }`。

### 4.2 Code Block（代码与原始记录视图）
- **样式**：容器 `bg: --asv-bg-subtle`，`border: var(--asv-border-width) solid var(--asv-border-default)`，圆角 `--asv-radius-lg`（`10px`），顶部 `28px` 轻量工具条（左侧语言/文件路径 `--asv-text-sm` mono，右侧“换行切换”与“复制”按钮，复制后临时显示 `Copied ✓` `1.5s`）。
- **性能保护**：使用 `--asv-font-mono` `12px / 1.5`；默认最大可视高度 `360px`（`overflow: auto`）；超过 `20,000` 字符自动截断渲染并提供“显示后 N 字符”增量加载按钮；所有文本均以纯文本节点挂载，禁止脚本执行。

### 4.3 Diff Viewer（文件变更对比视图）
- **展示模式**：默认 Unified（统一视图），宽屏（容器 `>= 860px`）可切换 Split（左右对照）；提供“仅看变更上下文（默认上下 3 行）”与“展开全部”。
- **样式**：
  - 左侧行号双列（旧行号 | 新行号），固定宽度 `44px` 右对齐，`tabular-nums`，`--asv-text-faint`，`user-select: none`（复制代码时不带出行号）。
  - 新增行：`bg: --asv-diff-add-bg`，前导 `+` 使用 `--asv-diff-add-fg`。
  - 删除行：`bg: --asv-diff-del-bg`，前导 `-` 使用 `--asv-diff-del-fg`。
  - 折叠区间栏：高 `26px`，`bg: --asv-bg-control`，居中显示 `··· 展开隐藏的 N 行 ···`。

### 4.4 Context Menu（右键上下文菜单）
- **触发**：支持会话列表项、时间线事件卡片、代码块与文件夹路径右键打开（亦支持键盘 `Shift+F10` / 行内 `⋯` 按钮同款弹出）。
- **结构**：复用 `Dropdown` 菜单视觉规范（宽 `196px–240px`，圆角 `--asv-radius-lg` `10px`，`padding: 4px`，`bg: --asv-bg-elevated`，`--asv-shadow-md`）。
- **菜单项**：行高 `28px`，左侧 `14px` 图标 + 功能名 + 右侧等宽快捷键提示（`--asv-text-muted`），分组间使用 `1px` 水平细线（`margin: 4px 6px`）；危险动作（如将来支持清理索引）置底并用 `--asv-status-danger` 标记。
- **边界防护**：打开时计算指针坐标与视口四边 `8px` 安全距离，自动向内翻折，不超出窗口边界。
