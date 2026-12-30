# Security Policy

Agent Session Viewer processes local Codex logs that may contain source code, shell commands, workspace paths, and credentials.

## Core Safeguards

- **Read-only source access**: Codex data files are never modified, truncated, or deleted.
- **Local-only processing**: No background telemetry or automatic remote uploads.
- **Untrusted text rendering**: Logged commands, tool arguments, and outputs are rendered strictly as text and are never executed.
- **Redacted exports**: Paths, account IDs, Git remotes, tokens, and secrets are scrubbed before export. Manual review before sharing exported files is still recommended.

## Reporting a Vulnerability

Do not paste real Codex sessions, API keys, or private workspace logs into public issues. Report security concerns privately to the repository maintainer with a minimal, sanitized reproduction.
