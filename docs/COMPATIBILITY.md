# Codex Compatibility Policy

## Scope

v0.1 targets **locally persisted Codex sessions only**. Cloud-only state, deleted files, and records outside current OS permissions are out of scope.

## Supported Local Artifacts

| Artifact | Role | Failure Handling |
| --- | --- | --- |
| `sessions/**/*.jsonl` | Primary rollout event stream | Single bad line emits `parse_error`; subsequent lines continue. |
| `sessions/**/*.jsonl.zst` | Compressed rollout stream | Streamed via Zstd decoder when implemented; explicit `unsupported` status otherwise. |
| `session_index.jsonl` | Fast session list & titles | Optional; fallback to scanning `sessions/`. |
| `state_5.sqlite` / `thread_history` | Optional metadata & thread links | Read-only hint only; schema drift never blocks rollout parsing. |

## Record Families

The canonical parser targets:
- `session_meta`
- `event_msg` (`task_started`, `task_complete`, `item_completed`, `token_count`, `thread_settings_applied`)
- `response_item` (`message`, `reasoning`, `function_call`, `function_call_output`, `custom_tool_call`, `custom_tool_call_output`, `agent_message`)
- `token_usage_record`, `turn_context`, `world_state`, and sub-agent metadata

## Compatibility States

Every normalized event carries a compatibility status:

- `supported` — Known record type and payload structure.
- `partial` — Known record envelope with an unrecognized `payload.type` or missing optional fields.
- `unknown` — Unrecognized top-level record type; raw JSON is preserved intact.
- `parse-error` — Malformed UTF-8 or invalid JSON line (emitted with event kind `parse_error`); raw snippet and line/byte offset are preserved.
- `unsupported` — Source format not yet decoded (e.g. compressed file before Zstd support lands).

## Forward-Compatibility Rules

1. **Never drop unknown records** — Store raw JSON in extension/raw fields so new Codex versions remain inspectable immediately.
2. **Never crash on partial writes** — Trailing incomplete lines while Codex is actively writing are buffered until `\n` arrives.
3. **Never claim unverified compatibility** — A Codex CLI/Desktop version is marked supported only after adding a sanitized fixture and passing automated regression tests.
4. **Keep fixtures clean** — Every compatibility fixture under `fixtures/sanitized/` must be manually scrubbed of real IDs, tokens, workspace paths, and proprietary code.
