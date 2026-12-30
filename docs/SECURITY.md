# 安全与隐私规范（Security & Privacy Policy）

Agent Session Viewer 处理开发者的本地 Codex 会话记录，其中可能包含源代码片段、Shell 命令、本地绝对路径、系统提示词与凭据。安全与隐私是项目的第一优先级边界。

---

## 1. 不可逾越的安全铁律

1. **原始会话文件绝对只读**：
   - Rust Core 与前端不得以写模式打开任何位于 `CODEX_HOME`（`~/.codex`）下的文件或目录。
   - 严禁修改、截断、重命名、移动或删除用户原始 Codex 会话。
2. **绝不重放或执行会话内容**：
   - 日志中的 Shell 命令、工具参数、脚本片段、Markdown 链接或 HTML 片段一律视作**不可信纯文本**。
   - 严禁调用系统 Shell 执行历史记录中的任何命令；前端渲染禁用 `eval`、`new Function` 与未消毒的 `innerHTML`。
3. **默认纯本机运行，零遥测**：
   - 应用默认不连接任何外部服务端，无任何后台埋点、崩溃上传或模型内容上报。
   - 本地 Web 调试模式（如启用）默认仅绑定 `127.0.0.1`，并校验 `Host` 与同源请求头（防御 DNS Rebinding 与跨站访问）。
4. **显式触发且强制脱敏的导出机制**：
   - 导出报告（JSON / Markdown）必须由用户明确点击按钮并在弹窗中确认脱敏预览后方可写入目标路径。

---

## 2. 脱敏引擎规范（Redaction Rules）

所有面向界面展示、剪贴板快捷脱敏复制及文件导出的路径与凭据，均需经过 `agent-core::redact` 处理：

| 敏感类别 | 脱敏处理规则 |
| --- | --- |
| 本机绝对路径 | 缩短或替换为占位符（如 `…/<workspace>` 或 `<USER_HOME>/…`），不暴露系统用户名与完整盘符层级 |
| Git Remote URL | 剥离内嵌用户名/Token 凭据（`https://user:token@…` -> `[REDACTED_GIT_REMOTE]`） |
| 凭据与密钥字段 | 对 `api_key`、`access_token`、`refresh_token`、`authorization`、`password`、`secret`、`cookie`、`session_token` 等键名值统一替换为 `[REDACTED]` |
| 文本内嵌 Secret 模式 | 对常见密钥前缀模式（如 `sk-...`、`ghp_...`、`Bearer ...`、`AKIA...` 等）执行保守正则掩码（含 UUID 小写变形，防止豁免绕过） |
| 账号与邮箱标识 | 默认在导出与脱敏视图中替换为 `[REDACTED_ACCOUNT]` / `[REDACTED_EMAIL]` |

**脱敏范围边界铁律**：
- 任何脱敏豁免规则**必须严格限定在协议结构位置**（例如仅限明确的只读元信息标识），**绝不允许仅凭字段名（如工具参数中出现 `signature`、`user_id`）豁免整块模型输出或工具入参**，避免工具入参里的密钥被漏放。
- 脱敏无法保证识别 100% 的未知秘密格式，导出确认界面必须醒目提示用户：**分享导出文件前请人工复核**。

---

## 3. Tauri 2 宿主与进程安全

1. **Capabilities 最小权限**：
   - 禁止开启宽泛的 `fs:allow-read` 通配权限；前端不能直接通过 JS `fs` API 读任意磁盘路径，所有文件读取统一经由 Rust `agent-core` 白名单命令。
   - 严格限制 CSP（Content Security Policy），禁止加载外部远程脚本（`script-src 'self'`）。
2. **外部链接与目录打开安全**：
   - 调用系统打开目录（如“打开 Codex Home”）前必须校验路径归属且仅接受显式用户点击；打开 URL 必须校验协议白名单（仅允许 `http://` / `https://`），且作为独立进程参数传参时禁止经过系统 Shell 拼接，防范 `-` 或 `/` 开头参数注入。
3. **测试与 Fixture 红线**：
   - 仓库内 `fixtures/sanitized/` 与测试代码严禁出现真实用户的 Codex 会话、真实用户名路径（如 `C:\Users\<真实用户名>`）、真实 Token、密钥或私有 Git 地址。
   - 自动化测试必须隔离 `HOME` / `USERPROFILE` / `CODEX_HOME` 到临时目录，严禁在测试中触碰开发者本机真实的 `~/.codex`。
