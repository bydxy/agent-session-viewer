# 开发工作流程与环境指南（Development Guide）

本指南说明如何在本地搭建开发与验证环境、在规范基线之上推进后续实现阶段，以及如何制作和校验脱敏测试样例。

> [!NOTE]
> 当前仓库处于 **阶段 1（工程规范与设计系统基线）**。`Cargo.toml`（阶段 2）、`apps/desktop` 与前端构建链（阶段 4）将在对应开发阶段按 [ARCHITECTURE.md](./ARCHITECTURE.md) 规范正式建立。

---

## 1. 环境准备

| 工具 / 组件 | 版本要求与用途 | 说明 |
| --- | --- | --- |
| Git | `2.40+` | 需支持多 `git worktree` 并行开发与 `git diff --check` |
| Node.js | `20+` LTS | 运行 `npm run check`、后续 Vite / TypeScript / ESLint / Playwright |
| Rust Toolchain | 稳定版（含 `cargo`、`rustfmt`、`clippy`） | 阶段 2 起用于 `crates/agent-core` 与 `crates/agent-cli` |
| Windows 系统依赖 | MSVC Build Tools + WebView2 Runtime | 阶段 4 构建 Tauri 2 桌面端与实测 Windows DPI/窗口栏必需 |
| macOS 系统依赖 | Xcode Command Line Tools | 阶段 4 构建原生 `.app` 与验证 `HiddenInset` 标题栏必需 |
| Linux 系统依赖 | `libwebkit2gtk-4.1-dev`、`libayatana-appindicator3-dev` 等 Tauri 依赖 | 阶段 4 构建与验证禁用全局 blur 下的渲染帧率 |

---

## 2. 当前基线快速检查（阶段 1）

在仓库根目录执行：

```bash
npm run check
git diff --check
```

- `npm run check` 运行 [scripts/check-repository.mjs](../scripts/check-repository.mjs)，验证必需规范文档、资源文件、双语首页关键标记与 Markdown 相对链接完整无缺，并静态扫描仓库文本中是否存在未脱敏绝对家目录、私钥标记或活性 Token 模式。
- `git diff --check` 检查提交变更中是否存在尾随空格、冲突标记或文件末尾异常空行。

---

## 3. 正式开发阶段的标准工作流（阶段 2 起）

### 3.1 建立隔离开发 Worktree
严禁在主分支共享工作区混写多个功能；每个工单创建独立 Worktree：

```bash
git worktree add ../asv-w2-parser -b codex/w2-parser main
cd ../asv-w2-parser
```

### 3.2 TDD 最小闭环
1. **写失败测试**：根据工单与 [TESTING.md](./TESTING.md)，先在 `tests/` 或对应模块测试区编写可复现目标行为或 Bug 的用例（隔离 `CODEX_HOME` 到 `TempDir`），运行确认它失败。
2. **最小实现**：仅在授权 Write Scope 内编写最小清晰实现，严格遵循 [CODE_STANDARDS.md](./CODE_STANDARDS.md) 与 [DESIGN_TOKENS.md](./DESIGN_TOKENS.md)。
3. **局部与全量校验**：

```bash
# Rust 相关改动（阶段 2+）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 前端相关改动（阶段 4+）
npx tsc --noEmit
npm run lint
npm test

# 仓库通用检查（所有阶段）
npm run check
git diff --check
```

### 3.3 集成与清理
通过主控审查并合并至集成分支后，及时移除已完结的临时 Worktree：

```bash
git worktree remove ../asv-w2-parser
git branch -d codex/w2-parser
```

---

## 4. 脱敏 Fixture 制作与准入规范

用于解析器回归和压力测试的 Codex 样例统一存放于 `fixtures/sanitized/`，必须遵守：
1. **严禁直接拷贝真实 `~/.codex` 文件入库**；必须先经过人工清理与脱敏脚本校验。
2. **覆盖完整场景**：每个版本序列应包含正常回合、工具调用（`exec_command` / `apply_patch`）、子 Agent 分支、半行截断、`parse_error` 损坏行、未知 `payload.type` 与大文本输出边界样例。
3. **敏感信息红线校验**：样例内不得出现真实系统用户名、真实公司域名、私有 Git URL、真实邮箱或看似真实的活跃 API Key（测试密钥统一使用显式假标记如 `sk-test-redacted-0000`）。
4. **命名规范**：按来源与特性命名，如 `fixtures/sanitized/codex-cli-rollout-basic.jsonl`、`codex-cli-unknown-payload.jsonl`、`stress-50k-events.jsonl.zst`（压测大文件建议使用确定性脚本按需生成，避免仓库体积膨胀）。
