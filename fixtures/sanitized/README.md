# Sanitized Codex fixtures

Fixture corpus for Agent Session Viewer

## Layout

- `basic/` covers a normal rollout, tool calls, patch text, usage records, lifecycle events, and `session_index.jsonl`.
- `subagents/` covers a parent rollout, a child rollout, linked turn and session identifiers, parallel calls, and a retryable error.
- `edge-cases/` contains an empty file, an incomplete final JSON line, malformed JSON followed by valid lines, unknown records, and partial payload types.
- `redaction/` contains synthetic path, remote, credential, and protocol-position cases. Every credential uses an explicit `test-redacted` marker.
- `compressed/` contains a valid RFC 8878 Zstandard frame with JSONL content.
- `metadata/state_5.sqlite` is a tiny queryable sample with `threads` and `thread_history` tables.

All paths use `/<USER_HOME>/...` or `C:\Users\<USER_HOME>\...`. Identifiers, domains, and credentials are fictional. The source files are safe to copy into an isolated `CODEX_HOME` during tests.

The stress generator and verifier live beside this README. Generate a deterministic dataset with `python fixtures/sanitized/generate_stress_fixtures.py --count 10000 --seed 20260501 --out-dir <TARGET> --zst`.
\n
