# 性能优化规范（Performance Guidelines）

本项目面向动辄数千条事件、数百 MB 到数 GB 级本地历史日志的 Codex 使用场景，必须保持**启动快、内存稳、滚动跟手、检索不卡顿**。

---

## 1. 量化性能基线目标

| 指标 | 目标基线（参考常规现代开发机） | 超标处理要求 |
| --- | --- | --- |
| 冷启动到首屏可交互（TTI） | `< 600 ms`（桌面空库或已有索引） | 阻断阶段验收，排查同步扫描与主线程阻塞 |
| 空闲常驻内存（RSS，含 WebView） | `< 180 MB`（日常浏览） | 分析 WebView 图层驻留与 JS 缓存对象 |
| 增量读取单次唤醒开销 | `< 10 ms`（追加数条 JSONL） | 检查是否误触发全量重解析或全量重绘 |
| 单会话 10,000+ 条事件列表滚动 | 稳定 `60 fps`（无掉帧卡顿） | 必须启用虚拟滚动与按需展开 `raw` JSON |
| 跨会话 FTS5 关键字检索响应 | `< 150 ms`（万级事件索引命中列表） | 检查 SQLite 索引执行计划与局部回读范围 |
| 压力测试峰值内存（50k 事件单会话） | 后端解析峰值 `< 150 MB`；前端渲染常驻 `< 250 MB` | 禁止一次性全量反序列化或全量构建 DOM |

---

## 2. 后端（Rust Core）性能准则

1. **流式解析，禁止整文件读入内存**：
   - 使用 `BufReader` / `zstd::stream::Decoder` 流式按行读取，单行缓冲区设置合理上限保护，防止恶意或畸形超长行导致 OOM。
   - **禁止使用 `fs::read_to_string` 读取整个 rollout 文件**。
2. **字节偏移增量读取与防重算**：
   - 每次扫描记录 `(file_id, size, mtime_ns, byte_offset, last_line)`。
   - 文件仅追加时直接 `seek(SeekFrom::Start(byte_offset))` 读取增量部分；文件被截断或 inode 变更时回退到从头安全重算。
   - 轮询或健康检查接口（如状态获取）不得在请求热路径上重扫目录或重算全库统计。
3. **SQLite + FTS5 轻量索引策略**：
   - `events_fts` 必须采用 `content=''`、`detail='none'` 模式，只存储索引词项（按词与 CJK 双字切片分词），**禁止把完整回复、超长命令输出或 base64 图片数据写入 FTS 表**。
   - 检索命中后仅根据 `events` 记录的 `line` / `byte_offset` 对目标文件执行局部寻址回读，提取高亮上下文。
   - 批量入库必须包裹在单个 SQLite 事务内（如每 500–1000 条提交一次），严禁逐条自动提交事务。
4. **Tokio 并发与背压控制**：
   - 使用有界 MPSC 队列向前端推送增量事件，并对高频事件做时间窗合并（如 `50–100 ms` 批处理一批新增事件再通知 UI），防止 Codex 高速输出工具日志时把 IPC 通道塞满。

---

## 3. 前端（React + WebView）性能准则

1. **虚拟滚动强制要求**：
   - 左侧长会话列表、中间时间线（Events >= 100 时，或统一接入）、Diff 长文件视图必须使用虚拟列表（如 `@tanstack/react-virtual`），视口外节点不挂载 DOM。
2. **按需加载与数据裁剪**：
   - `list_sessions` 只返回摘要字段；`get_session_detail` 按时间窗口/分段拉取事件；**事件的完整 `raw` JSON 仅在用户点击展开单条记录时按需请求/格式化**。
   - 超长代码块或命令输出默认折行预览（如最多前 20,000 字符或前 200 行），提供“加载更多 / 展开剩余 N 字符”按钮，避免单次向 DOM 塞入数 MB 文本节点导致 WebView 卡死。
3. **渲染与合成层优化（实测桌面平台差异）**：
   - **禁止大面积全屏或列表内 `backdrop-filter: blur()`**：Windows WebView2 与 Linux WebKitGTK 在集成显卡下全屏模糊会导致严重掉帧；弹窗遮罩统一采用纯半透明深色遮罩（`rgba`）。
   - **隐藏窗口休眠**：窗口最小化或隐藏超过 30s 后暂停无关动画并释放可重建离屏渲染状态；`onSight` / `IntersectionObserver` 仅对可见区域运行微交互。
   - **防布局抖动（Layout Thrashing）**：在首帧渲染前测量并预留滚动条宽度（`--asv-scrollbar-w`）；固定行高/占位骨架尺寸；禁止在高频切换 Tab 时修改根节点 `<html>` 上的动态尺寸变量引发全页样式重算（应限定到局部容器作用域）。
4. **核心代码体积预算**：
   - 阶段 4 建立前端构建时，必须配置主 Bundle 体积守卫检查（Gzip 与 Raw 大小预算），3D 视图与重型解析/图表组件必须通过路由/条件动态分包加载。

---

## 4. 实测性能基准记录（2026-12-30 Windows Release 实测）

以下数据来自本机真实 `--release` 构建产物（`crates/agent-cli`）与 Playwright / Edge 无头浏览器在隔离 `TempDir` 中的实际测量结果（基准脚本见 `tests/rust/benchmark.py` 与 `tests/e2e/perf-10k.spec.ts`）：

### 4.1 后端扫描、FTS5 检索、统计与重建对比（优化前 vs 流式分块 + SQL 聚合优化后）

| 数据规模（事件数 / 源 JSONL / SQLite） | 指标 | 优化前基线 | 优化后实测 | 达标情况 |
| --- | --- | --- | --- | --- |
| 10,000 events (1.79 MB / 6.09 MB) | 全量扫描耗时 / 峰值 RSS | `1337.48 ms` / `89.79 MB` | `2058.75 ms` / `20.11 MB` | RSS 降低 4.5x |
| 10,000 events | 索引重建 / FTS5 搜索 / 统计 | `1341.28 ms` / `70.52 ms` / `109.65 ms` | `1103.84 ms` / `75.40 ms` / `84.57 ms` | 搜索 `< 150 ms` |
| 50,000 events (8.97 MB / 30.30 MB) | 全量扫描耗时 / 峰值 RSS | `6505.37 ms` / `400.64 MB` | `4971.95 ms` / `20.73 MB` | **RSS 降至 20.73 MB（基线 `< 150 MB`）** |
| 50,000 events | 索引重建 / FTS5 搜索 / 统计 | `6695.78 ms` / `68.21 ms` / `310.96 ms` | `5022.48 ms` / `70.88 ms` / `124.38 ms` | 统计提速 2.5x |
| 100,000 events (17.94 MB / 60.71 MB) | 全量扫描耗时 / 峰值 RSS | `13087.50 ms` / `790.91 MB` | `9590.78 ms` / `20.88 MB` | **RSS 降低 37.9x，保持约 21 MB 恒定** |
| 100,000 events | 索引重建 / FTS5 搜索 / 统计 | `13469.12 ms` / `81.31 ms` / `615.51 ms` | `9757.37 ms` / `80.58 ms` / `184.69 ms` | 搜索 80.58 ms，统计提速 3.3x |

> 说明：优化机制包括 `parse_rollout_incremental_chunked`（每 1,000 条提交一批，消除整文件 `Vec<CanonicalEvent>` 驻留）、`get_session_summary_by_source`（免全量事件反序列化）、`prepare_cached` + `RETURNING rowid` 事务复用与 `IndexStore::compute_stats_overview` 纯 SQL 聚合。

### 4.2 前端冷启动、10k 虚拟滚动与产物分包实测

| 实测项目 | 实测结果 | 对应基线 / 说明 |
| --- | --- | --- |
| 10k 已索引归档冷启动 TTI | `290 ms` | 基线 `< 600 ms`（通过，`v0.1.1` Playwright 实测） |
| 10k 索引 HTTP + FTS5 检索接口 RTT | `20.8 ms`（含 UI 防抖总计 `279 ms`） | 基线 `< 150 ms`（通过） |
| 10k 事件 `@tanstack/react-virtual` 滚动 | `139.6 fps`（`avgDeltaMs = 7.16 ms`，DOM 仅挂载 `14–23` 行，滚动高度 `926,825 px`） | 基线稳定 `60 fps`（通过） |
| Vite 生产产物主 JS / 主 CSS | 主 JS `374.26 kB`（gzip `115.89 kB`）、主 CSS `54.24 kB`（gzip `8.33 kB`） | 含 `i18n` 双语词典；`timeline3d` 独立分包 `8.52 kB` JS + `1.96 kB` CSS |
| Windows Tauri 2 发布版进程内存（沙箱运行 `fixtures/sanitized/`） | Rust 桌面宿主 `35.15 MB` RSS（WebView2 6 进程合计 `446.59 MB`） | NSIS `0.1.1` 安装后实测，源目录 `8/8` 文件 SHA-256 零修改 |

### 4.3 `v0.1.1` 大容量归档非阻塞冷启动与并发读写实测（811 文件 / 1.914 GB）

针对真实大体积归档场景（合成隔离 `TempDir` 共 `811` 个 rollout 文件、`2,055,126,715 B` / `1.914 GB`、`51,093` 条事件），使用 `agent-desktop.exe` 与 `--release` `bench_desktop_191gb` 实测结果如下：

| 实测项目 | 实测结果 | 技术机制说明 |
| --- | --- | --- |
| 桌面端 GUI 冷启动原生窗口呈现（`bench-191gb.ps1`） | **`167 ms`** | `DesktopBackend::new()` 仅打开 WAL 连接，完全移除同步 `sync_once()` 阻塞 |
| `DesktopBackend::new()` / `ArchiveWatcher::start()` | `32.77–36.36 ms`（冷）/ `4.54 ms`（热） · Watcher `0.34–0.42 ms` | 后台 `spawn_blocking` 独立写库，按 `mtime_ns DESC` 倒序优先入库最新会话 |
| 首批最新会话前端可见延迟（`first_batch_ms`） | **`125.66–129.46 ms`** | 解析首份最新会话及每 `250 ms` / `6` 文件增量推送 `archive://updated` |
| 1.914 GB 后台建库期间前端并发查询耗时 | 列表 `0.63 ms`（短窗）/ `78.85 ms`（460 次并发峰值）、详情 `19.75 ms` | 读写连接分离 + `count_sessions` / `event_belongs_to_session` SQL 索引定位 + `write_lock` |
| 后台建库中途关闭桌面窗口中止耗时 | **`108 ms`**（GUI `WM_CLOSE`）/ `255.55 ms`（核心测试取消） | 文件与分块粒度的 `ShutdownToken` 协作中断 |
| 811 文件 / 1.914 GB 热启动复扫与全量冷建库 | 热复扫 `436.32 ms` · 全量冷建库 `144.64 s`（后台运行不阻塞 UI） | `Redactor::shared()` 全局正则缓存与零拷贝 `Cow` 快路径 |
