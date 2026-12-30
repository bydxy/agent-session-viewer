# 设计变量规范（Design Tokens）

本文件定义 **Agent Session Viewer（agent会话展示）** 的全部基础与语义化 Design Tokens。所有 CSS 变量统一使用 `--asv-*` 前缀。**禁止任何组件绕过本表硬编码颜色、字号、圆角、间距、阴影或动画曲线。**

---

## 1. 主题机制与动态基准变量

- 根节点 `:root` 默认承载浅色（Light）Tokens；在 `@media (prefers-color-scheme: dark)` 下当 `:root:not([data-theme="light"])` 时自动切换深色（Dark）Tokens；显式指定 `:root[data-theme="dark"]` 强制深色。
- 浏览器原生控件同步：`:root { color-scheme: light dark; }`；`:root[data-theme="light"] body { color-scheme: light only; }`；`:root[data-theme="dark"] body { color-scheme: dark; }`。
- 首帧脚本实时注入两个运行时物理变量：
  - `--asv-dpx`：`calc(1px / <devicePixelRatio>)`（用于物理像素吸附）
  - `--asv-scrollbar-w`：测得的系统滚动条占位宽度（用于防布局抖动）

---

## 2. 色彩系统（Color Tokens）

### 2.1 背景色与容器层级（Surfaces）

| Token | 浅色主题（Light） | 深色主题（Dark） | 使用场景 |
| --- | --- | --- | --- |
| `--asv-bg-canvas` | `#F4F5F7` | `#16171B` | 应用底层背景、左右可折叠侧栏背景 |
| `--asv-bg-surface` | `#FFFFFF` | `#1F2127` | 主工作区卡片、表格、弹窗主体、下拉菜单实底 |
| `--asv-bg-subtle` | `#F9FAFB` | `#1A1C21` | 折叠展开内区、代码块底色、次级嵌套列表 |
| `--asv-bg-elevated` | `#FFFFFF` | `#252830` | 浮层、Popover、Context Menu、Toast 实底 |
| `--asv-bg-control` | `#ECEEF2` | `#2A2D37` | 次级按钮、标签、胶囊默认背景 |
| `--asv-bg-control-hover` | `#E2E5EB` | `#343844` | 控件悬停态背景 |
| `--asv-bg-control-active` | `#D8DCE4` | `#3D4250` | 控件按压态或开关激活微弱背景 |
| `--asv-bg-selection` | `rgba(67, 56, 202, 0.10)` | `rgba(129, 140, 248, 0.16)` | 列表选中行、搜索关键词高亮背景 |
| `--asv-bg-scrim` | `rgba(15, 17, 23, 0.28)` | `rgba(0, 0, 0, 0.48)` | Modal / Drawer 半透明遮罩（不使用全屏 blur） |

### 2.2 边框与分隔线（Borders）

| Token | 浅色主题（Light） | 深色主题（Dark） | 使用场景 |
| --- | --- | --- | --- |
| `--asv-border-default` | `#E1E3E9` | `#2F333E` | 主容器、输入框、按钮、弹窗外轮廓线（`1px`） |
| `--asv-border-subtle` | `#ECEEF2` | `#272A33` | 列表行间内部分割线、侧栏分栏细线 |
| `--asv-border-strong` | `#C5C9D4` | `#424857` | 悬停/聚焦态输入边框、拖拽分割线高亮 |
| `--asv-border-focus` | `var(--asv-accent)` | `var(--asv-accent)` | 键盘 `:focus-visible` 焦点外框 |

### 2.3 文字颜色层级（Text Hierarchy）

| Token | 浅色主题（Light） | 深色主题（Dark） | 最低对比度 | 使用场景 |
| --- | --- | --- | --- | --- |
| `--asv-text-primary` | `#16181D` | `#EDEFF4` | `>= 12:1` | 主标题、会话名、正文内容、关键数值 |
| `--asv-text-secondary` | `#424652` | `#B8BECB` | `>= 7:1` | 次级摘要、表单标签、非激活导航文字 |
| `--asv-text-muted` | `#5E6472` | `#9198A8` | `>= 4.5:1` | 时间戳、元数据、按钮静音文字、辅助说明 |
| `--asv-text-faint` | `#747B8A` | `#7B8292` | `>= 3.8:1` | 输入框 Placeholder、折叠计数、非正文分隔符 |
| `--asv-text-disabled` | `rgba(22, 24, 29, 0.36)` | `rgba(237, 239, 244, 0.36)` | — | 禁用态控件文字与图标 |

### 2.4 主色与语义状态色（Accent & Semantic）

| Token | 浅色主题（Light） | 深色主题（Dark） | 使用场景 |
| --- | --- | --- | --- |
| `--asv-accent` | `#4338CA` | `#818CF8` | 主行动按钮填充、焦点环、激活标记点 |
| `--asv-accent-hover` | `#3730A3` | `#949EFA` | 主按钮悬停态 |
| `--asv-accent-soft` | `#EEF0FF` | `rgba(129, 140, 248, 0.16)` | 选中胶囊、搜索匹配底色 |
| `--asv-accent-fg` | `#FFFFFF` | `#12141C` | `--asv-accent` 实心按钮内部文字颜色 |
| `--asv-switch-thumb` | `#FFFFFF` | `#FFFFFF` | `Switch` 开关圆形滑块填充色 |
| `--asv-status-success` | `#15803D` | `#4ADE80` | 任务完成、运行正常、只读安全指示点 |
| `--asv-status-success-soft` | `#E6F5EC` | `rgba(74, 222, 128, 0.14)` | 成功状态标签微弱底色 |
| `--asv-status-warning` | `#B45309` | `#FBBF24` | `partial` / `unknown` 降级提醒、限流重试 |
| `--asv-status-warning-soft` | `#FEF3E2` | `rgba(251, 191, 36, 0.14)` | 警告标签微弱底色 |
| `--asv-status-danger` | `#B91C1C` | `#F87171` | `parse_error`、工具失败、删除/不可逆确认 |
| `--asv-status-danger-soft` | `#FEECEC` | `rgba(248, 113, 113, 0.14)` | 错误态胶囊底色（配合 `×` 形状标记） |
| `--asv-status-info` | `#1D4ED8` | `#60A5FA` | 进行中 `running`、工具调用指示 |
| `--asv-status-info-soft` | `#EBF2FE` | `rgba(96, 165, 250, 0.14)` | 工具调用/进行中标签底色 |

### 2.5 代码与 Diff 专用色（Code & Diff）

| Token | 浅色主题（Light） | 深色主题（Dark） | 使用场景 |
| --- | --- | --- | --- |
| `--asv-diff-add-bg` | `rgba(22, 163, 74, 0.10)` | `rgba(34, 197, 94, 0.14)` | Diff 新增行整行底色 |
| `--asv-diff-add-fg` | `#166534` | `#86EFAC` | Diff 新增行 `+` 符号与高亮字色 |
| `--asv-diff-del-bg` | `rgba(220, 38, 38, 0.10)` | `rgba(239, 68, 68, 0.15)` | Diff 删除行整行底色 |
| `--asv-diff-del-fg` | `#991B1B` | `#FCA5A5` | Diff 删除行 `-` 符号与高亮字色 |
| `--asv-syntax-string` | `#15803D` | `#86EFAC` | JSON / 代码字符串高亮 |
| `--asv-syntax-key` | `#4338CA` | `#A5B4FC` | JSON 键名 / 关键字 |
| `--asv-syntax-number` | `#B45309` | `#FCD34D` | 数字与布尔字面量 |
| `--asv-syntax-comment` | `#6B7280` | `#7E8696` | 注释与次要元数据 |

---

## 3. 字体排版体系（Typography Tokens）

### 3.1 字体家族
- `--asv-font-sans`：
  - macOS / Linux：`-apple-system, BlinkMacSystemFont, "SF Pro Text", "Inter", system-ui, sans-serif`
  - Windows（`html.win`）：`"Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei", system-ui, sans-serif`
- `--asv-font-mono`：
  - macOS / Linux：`ui-monospace, "SF Mono", Menlo, monospace`
  - Windows（`html.win`）：`"Cascadia Mono", Consolas, "Microsoft YaHei UI", "Microsoft YaHei", monospace`

### 3.2 字号、字重与行高

| Token | 字号 | 行高 | 默认字重 | 使用场景 |
| --- | --- | --- | --- | --- |
| `--asv-text-xs` | `11px` | `1.35` (`15px`) | `400` / `500` | 微型状态标签、快捷键提示 `kbd`、字节偏移副标 |
| `--asv-text-sm` | `12px` | `1.40` (`17px`) | `400` / `500` | 辅助说明、表头、表单标签、次级按钮、时间线元信息 |
| `--asv-text-base` | `13px` | `1.45` (`19px`) | `400` / `500` | 全局基准正文、列表行、输入框、时间线摘要 |
| `--asv-text-md` | `14px` | `1.40` (`20px`) | `600` | 区块标题、弹窗/抽屉标题、分组折叠头 |
| `--asv-text-lg` | `16px` | `1.35` (`22px`) | `600` | 当前选中会话主标题 |
| `--asv-text-xl` | `20px` | `1.25` (`25px`) | `600` | 概览关键数字（KPI）与空状态主引导标题 |
| `--asv-text-code` | `12px` | `1.50` (`18px`) | `400` | Code Block、Diff Viewer、Raw JSON 面板 |

- 字重变量：`--asv-weight-regular: 400`、`--asv-weight-medium: 500`、`--asv-weight-semibold: 600`（正文与标题不使用 `700+` 过重粗体）。
- 数字等宽：`--asv-num-variant: tabular-nums`。

---

## 4. 间距、圆角、边框与阴影体系

### 4.1 间距体系（4px 基准网格）

| Token | 数值 | 典型用途 |
| --- | --- | --- |
| `--asv-space-0-5` | `2px` | Segmented Control 内轨道边距、紧密徽章间距 |
| `--asv-space-1` | `4px` | 图标与紧凑标签间隙、同行微元素间距 |
| `--asv-space-1-5` | `6px` | 菜单项内间距、表单内紧凑按钮间距 |
| `--asv-space-2` | `8px` | 常规按钮组间距、图标与文字间距、输入框水平内距 |
| `--asv-space-3` | `12px` | 卡片内边距（紧凑）、列表项左右内距、面板列间隙 |
| `--asv-space-4` | `16px` | 标准区块间距、Dialog 垂直内距、工作区边距 |
| `--asv-space-5` | `20px` | 弹窗头部/底部内距、主区块上下留白 |
| `--asv-space-6` | `24px` | 主工作区顶部/左右舒适留白、表单分组间距 |
| `--asv-space-8` | `32px` | 空状态内留白、大段落间距 |

### 4.2 圆角体系（Border Radius）

| Token | 数值 | 典型用途 |
| --- | --- | --- |
| `--asv-radius-xs` | `4px` | 内联 `kbd`、行内代码标签、微型徽章 |
| `--asv-radius-sm` | `6px` | 紧凑按钮（24px）、下拉菜单项、Segmented 滑块、侧栏列表行（Session Item） |
| `--asv-radius-md` | `8px` | 标准按钮（28px）、Input 输入框、工具条按钮、Tooltip 卡片 |
| `--asv-radius-lg` | `10px` | 时间线事件卡片、List 分组盒、代码块容器（Code Block）、Toast、Context Menu |
| `--asv-radius-xl` | `12px` | Popover / Dropdown 外框 |
| `--asv-radius-2xl` | `14px` | Modal Dialog 外框 |
| `--asv-radius-full` | `9999px` | Switch 开关轨道、状态圆点、胶囊徽章 |

### 4.3 边框与物理像素对齐

| Token | 值 / 公式 | 用途 |
| --- | --- | --- |
| `--asv-border-width` | `1px` | 通用边框与分割线宽度 |
| `--asv-border-control-w` | `1.5px` | Checkbox 外框与高辨识微控件描边 |
| `--asv-px-2` | `round(2px, var(--asv-dpx, 1px))` | 极细进度指示线 |
| `--asv-px-4` | `round(4px, var(--asv-dpx, 1px))` | 配额/索引进度条、滚动条微线 |
| `--asv-focus-ring-w` | `2px` | 焦点环线宽（`outline-offset: 1px` 或表单内嵌 `-2px`） |

### 4.4 阴影体系（Elevation，禁止发光阴影）

| Token | 浅色主题（Light） | 深色主题（Dark） | 使用场景 |
| --- | --- | --- | --- |
| `--asv-shadow-xs` | `0 1px 2px rgba(15, 17, 23, 0.06)` | `0 1px 2px rgba(0, 0, 0, 0.28)` | Segmented 滑块、微小悬浮开关旋钮 |
| `--asv-shadow-md` | `0 8px 24px rgba(15, 17, 23, 0.12), 0 0 0 1px var(--asv-border-default)` | `0 10px 28px rgba(0, 0, 0, 0.45), 0 0 0 1px var(--asv-border-default)` | Dropdown、Context Menu、Tooltip、Toast、浮动模式 Drawer |
| `--asv-shadow-lg` | `0 20px 50px rgba(15, 17, 23, 0.18), 0 0 0 1px var(--asv-border-default)` | `0 24px 60px rgba(0, 0, 0, 0.60), 0 0 0 1px var(--asv-border-default)` | Modal Dialog |

---

## 5. 图标与动效 Tokens

### 5.1 图标规格
- `--asv-icon-xs`: `12px`（排序箭头、菜单折叠 chevron、微徽章内部符号）
- `--asv-icon-sm`: `14px`（按钮内图标、输入框搜索图标、列表次级操作图标）
- `--asv-icon-md`: `16px`（侧栏导航图标、Toolbar 工具按钮、时间线事件节点图标）
- `--asv-icon-lg`: `20px`（空状态指示、Dialog 警告图标）
- 风格约束：单色线性 SVG，统一 `viewBox="0 0 16 16"`（或 `20 20`），`stroke="currentColor"`，`stroke-width="1.5"`，`stroke-linecap="round"`，`stroke-linejoin="round"`；图标几何中心与 ViewBox 中心误差 `<= 0.1` 单位，保证与文字 `align-items: center` 天然居中。

### 5.2 动画时长与缓动曲线
- `--asv-duration-instant`: `0ms`（开启 `prefers-reduced-motion: reduce` 时的位移缩放回退）
- `--asv-duration-fast`: `120ms`（悬停底色、Tooltip 显隐、开关颜色过渡）
- `--asv-duration-normal`: `180ms`（Dropdown/Popover 弹出、折叠展开、Segmented 滑块移动、Tab 切换）
- `--asv-duration-panel`: `220ms`（Drawer 侧滑抽屉进出场）
- `--asv-duration-slow`: `260ms`（Modal Dialog 进出场）
- `--asv-duration-theme`: `300ms`（主题切换全局 Root View Transition 淡入淡出）
- `--asv-ease-standard`: `cubic-bezier(0.2, 0.8, 0.2, 1)`（标准快启稳停曲线）
- `--asv-ease-out`: `cubic-bezier(0.23, 1, 0.32, 1)`（弹层/抽屉减速曲线）
- 交互按压微反馈：仅按钮与可点胶囊允许 `transform: scale(0.97)`（`active`）；**列表整行、侧栏导航行、表格行按压只改变背景明度，严禁缩放**。
