#!/usr/bin/env python3
"""Validate the sanitized Codex fixture corpus without executing fixture content."""

from __future__ import annotations

import json
import re
import shutil
import sqlite3
import subprocess
import sys
from pathlib import Path
from typing import Any, Iterable

ROOT = Path(__file__).resolve().parent
EXPECTED_FILES = (
    "README.md",
    "basic/sessions/2026/05/01/rollout-basic.jsonl",
    "basic/session_index.jsonl",
    "subagents/sessions/2026/05/01/rollout-parent.jsonl",
    "subagents/sessions/2026/05/01/rollout-child-worker.jsonl",
    "edge-cases/sessions/2026/05/02/rollout-empty.jsonl",
    "edge-cases/sessions/2026/05/02/rollout-partial.jsonl",
    "edge-cases/sessions/2026/05/02/rollout-malformed-and-unknown.jsonl",
    "redaction/sessions/2026/05/02/rollout-redaction.jsonl",
    "compressed/sessions/2026/05/03/rollout-compressed.jsonl.zst",
    "metadata/state_5.sqlite",
    "generate_stress_fixtures.py",
)

class VerificationError(AssertionError):
    pass

def require(condition: bool, message: str) -> None:
    if not condition:
        raise VerificationError(message)

def json_records(path: Path) -> list[dict[str, Any]]:
    data = path.read_bytes()
    require(data != b"", f"{path.relative_to(ROOT)} must not be empty")
    require(data.endswith(b"\n"), f"{path.relative_to(ROOT)} must end with LF")
    result: list[dict[str, Any]] = []
    for number, raw in enumerate(data.splitlines(), 1):
        require(raw.strip() != b"", f"{path.relative_to(ROOT)}:{number} is blank")
        try:
            value = json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise VerificationError(f"{path.relative_to(ROOT)}:{number} invalid JSON: {exc}") from exc
        require(isinstance(value, dict), f"{path.relative_to(ROOT)}:{number} is not an object")
        result.append(value)
    return result

def parse_with_errors(path: Path) -> tuple[list[dict[str, Any]], list[int], bool]:
    data = path.read_bytes()
    result: list[dict[str, Any]] = []
    invalid: list[int] = []
    for number, raw in enumerate(data.splitlines(), 1):
        if not raw.strip():
            invalid.append(number)
            continue
        try:
            value = json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            invalid.append(number)
            continue
        if isinstance(value, dict):
            result.append(value)
        else:
            invalid.append(number)
    return result, invalid, data.endswith(b"\n")

def top_type(record: dict[str, Any]) -> str | None:
    value = record.get("type", record.get("record_type"))
    return value if isinstance(value, str) else None

def nested_type(record: dict[str, Any]) -> str | None:
    payload = record.get("payload")
    value = payload.get("type") if isinstance(payload, dict) else None
    return value if isinstance(value, str) else None

def all_strings(value: Any) -> Iterable[str]:
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for key, item in value.items():
            yield from all_strings(key)
            yield from all_strings(item)
    elif isinstance(value, list):
        for item in value:
            yield from all_strings(item)

def verify_expected_files() -> None:
    for relative in EXPECTED_FILES:
        require((ROOT / relative).is_file(), f"missing fixture: {relative}")

def verify_basic() -> None:
    records = json_records(ROOT / "basic/sessions/2026/05/01/rollout-basic.jsonl")
    top = {top_type(item) for item in records}
    required_top = {"session_meta", "turn_context", "response_item", "token_usage_record", "event_msg"}
    require(required_top <= top, f"basic missing top-level types: {sorted(required_top - top)}")
    payloads = {nested_type(item) for item in records}
    required_payloads = {"message", "reasoning", "function_call", "function_call_output", "custom_tool_call"}
    require(required_payloads <= payloads, f"basic missing payload types: {sorted(required_payloads - payloads)}")
    event_names = {
        item.get("payload", {}).get("type")
        for item in records
        if top_type(item) == "event_msg" and isinstance(item.get("payload"), dict)
    }
    require({"task_started", "item_completed", "token_count", "task_complete"} <= event_names,
            "basic missing required event_msg payloads")
    index_records = json_records(ROOT / "basic/session_index.jsonl")
    require(index_records, "basic/session_index.jsonl has no records")
    require(any("rollout-basic" in json.dumps(item) for item in index_records),
            "session index does not reference basic rollout")

def verify_subagents() -> None:
    parent = json_records(ROOT / "subagents/sessions/2026/05/01/rollout-parent.jsonl")
    child = json_records(ROOT / "subagents/sessions/2026/05/01/rollout-child-worker.jsonl")
    parent_text = json.dumps(parent, ensure_ascii=False).lower()
    child_text = json.dumps(child, ensure_ascii=False).lower()
    require(any(nested_type(item) == "agent_message" for item in parent), "parent has no agent_message")
    require("child" in parent_text and "parent" in child_text, "parent/child linkage is absent")
    require(any(nested_type(item) == "custom_tool_call" for item in parent + child), "subagents have no tool calls")
    require(any(top_type(item) == "event_msg" and nested_type(item) in {"error", "retry"}
                for item in parent + child), "subagents have no error/retry event")
    calls = [item for item in parent + child
             if nested_type(item) in {"function_call", "custom_tool_call"}]
    turn_ids = [item.get("payload", {}).get("turn_id") for item in calls if isinstance(item.get("payload"), dict) and item.get("payload", {}).get("turn_id") is not None]
    require(len(calls) >= 2 and len(set(turn_ids)) < len(turn_ids),
            "subagents lack parallel calls sharing a turn_id")

def verify_edge_cases() -> None:
    empty = ROOT / "edge-cases/sessions/2026/05/02/rollout-empty.jsonl"
    require(empty.stat().st_size == 0, "rollout-empty.jsonl is not zero bytes")
    partial = ROOT / "edge-cases/sessions/2026/05/02/rollout-partial.jsonl"
    complete, invalid, final_lf = parse_with_errors(partial)
    require(complete and invalid and not final_lf, "partial fixture lacks an incomplete final line")
    malformed = ROOT / "edge-cases/sessions/2026/05/02/rollout-malformed-and-unknown.jsonl"
    records, invalid_lines, final_lf = parse_with_errors(malformed)
    require(final_lf and len(invalid_lines) == 1, "malformed fixture must have one broken middle line")
    require(len(records) >= 4, "malformed fixture has too few valid records")
    known = {"session_meta", "turn_context", "response_item", "event_msg", "token_usage_record"}
    require(any(top_type(item) not in known for item in records), "unknown top-level type is missing")
    require(any(nested_type(item) == "future_payload" for item in records), "unknown payload type is missing")
    require(
        any(
            isinstance(item.get("extensions"), dict)
            or (
                isinstance(item.get("payload"), dict)
                and isinstance(item["payload"].get("extensions"), dict)
            )
            for item in records
        ),
        "extension keys are missing",
    )

def verify_redaction() -> None:
    path = ROOT / "redaction/sessions/2026/05/02/rollout-redaction.jsonl"
    records = json_records(path)
    text = path.read_text(encoding="utf-8")
    markers = (
        "sk-test-redacted-alpha0001",
        "Bearer test-redacted-jwt-placeholder",
        "redacted-user:redacted-pass@example.invalid",
        "api_key", "authorization", "password", "secret", "cookie",
        "access_token", "signature", "user_id",
    )
    for marker in markers:
        require(marker in text, f"redaction fixture missing marker {marker}")
    calls = [item.get("payload", {}) for item in records if nested_type(item) == "function_call"]
    require(calls, "redaction fixture has no function_call")
    nested_text = json.dumps(calls, ensure_ascii=False)
    for marker in ("api_key", "authorization", "password", "secret", "cookie", "access_token", "signature", "user_id"):
        require(marker in nested_text, f"{marker} is not nested in function_call arguments")

def decode_raw_zstd(data: bytes) -> bytes:
    if not data.startswith(b"\x28\xb5\x2f\xfd"):
        raise VerificationError("compressed fixture lacks Zstandard magic")
    cursor = 4
    require(cursor < len(data), "truncated Zstandard frame header")
    descriptor = data[cursor]
    cursor += 1
    require(not (descriptor & 0x08), "reserved Zstandard frame-header bit is set")
    single = bool(descriptor & 0x20)
    fcs_flag = descriptor >> 6
    dict_flag = descriptor & 0x03
    if not single:
        require(cursor < len(data), "missing Zstandard window descriptor")
        cursor += 1
    cursor += (0, 1, 2, 4)[dict_flag]
    require(cursor <= len(data), "truncated Zstandard dictionary id")
    fcs_size = (1 if single else 0) if fcs_flag == 0 else (2, 4, 8)[fcs_flag - 1]
    require(cursor + fcs_size <= len(data), "truncated Zstandard content size")
    cursor += fcs_size
    output = bytearray()
    while True:
        require(cursor + 3 <= len(data), "truncated Zstandard block header")
        header = int.from_bytes(data[cursor:cursor + 3], "little")
        cursor += 3
        last = bool(header & 1)
        block_type = (header >> 1) & 3
        block_size = header >> 3
        require(cursor + block_size <= len(data), "truncated Zstandard block payload")
        block = data[cursor:cursor + block_size]
        cursor += block_size
        if block_type == 0:
            output.extend(block)
        elif block_type == 1:
            raise VerificationError("RLE blocks require a zstandard decoder")
        elif block_type == 2:
            raise VerificationError("compressed blocks require the zstandard package or CLI")
        else:
            raise VerificationError("reserved Zstandard block type")
        if last:
            break
    return bytes(output)

def decompress_zstd(path: Path) -> bytes:
    try:
        import zstandard  # type: ignore[import-not-found]
    except ImportError:
        zstandard = None
    if zstandard is not None:
        return zstandard.ZstdDecompressor().decompress(path.read_bytes())
    executable = shutil.which("zstd")
    if executable:
        result = subprocess.run([executable, "-dc", str(path)], check=False, capture_output=True)
        require(result.returncode == 0, f"zstd failed with exit code {result.returncode}")
        return result.stdout
    return decode_raw_zstd(path.read_bytes())

def hygiene_patterns() -> tuple[tuple[re.Pattern[str], str], ...]:
    return (
        (re.compile(r"[A-Za-z]:\\Users\\(?!<)[A-Za-z0-9._-]{2,}"), "real Windows home path"),
        (re.compile(r"(?:^|[\s'\"])/(?:Users|home)/(?!<|\.\.\.)[A-Za-z0-9._-]{2,}"), "real POSIX home path"),
        (re.compile(r"\bsk-(?!test-redacted)[A-Za-z0-9_-]{16,}"), "active-looking API key"),
        (re.compile(r"ghp_[A-Za-z0-9]{12,}"), "GitHub token"),
        (re.compile(r"AKIA[0-9A-Z]{16}"), "AWS access key"),
        (re.compile(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----"), "private key header"),
    )


def verify_text_hygiene(content: str, label: str) -> None:
    for pattern, name in hygiene_patterns():
        require(not pattern.search(content), f"{label} contains {name}")


def verify_compressed() -> None:
    decoded = decompress_zstd(ROOT / "compressed/sessions/2026/05/03/rollout-compressed.jsonl.zst")
    require(decoded.endswith(b"\n"), "decompressed fixture must end with LF")
    lines = decoded.splitlines()
    require(lines, "decompressed fixture has no lines")
    for number, line in enumerate(lines, 1):
        try:
            value = json.loads(line.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise VerificationError(f"compressed line {number} invalid JSON: {exc}") from exc
        require(isinstance(value, dict), f"compressed line {number} is not an object")
    verify_text_hygiene(decoded.decode("utf-8"), "compressed fixture")


def verify_sqlite() -> None:
    path = ROOT / "metadata/state_5.sqlite"
    connection = sqlite3.connect(f"file:{path.as_posix()}?mode=ro", uri=True)
    try:
        names = {row[0] for row in connection.execute(
            "SELECT name FROM sqlite_master WHERE type = 'table'"
        )}
        for table in ("threads", "thread_history"):
            require(table in names, f"SQLite metadata lacks {table} table")
            connection.execute(f'SELECT * FROM "{table}" LIMIT 1').fetchone()
    finally:
        connection.close()

def verify_hygiene() -> None:
    for path in ROOT.rglob("*"):
        if not path.is_file() or path.suffix.lower() in {".sqlite", ".zst", ".pyc"}:
            continue
        if path.resolve() == Path(__file__).resolve():
            continue
        verify_text_hygiene(path.read_text(encoding="utf-8"), str(path.relative_to(ROOT)))

def main() -> int:
    try:
        verify_expected_files()
        verify_basic()
        verify_subagents()
        verify_edge_cases()
        verify_redaction()
        verify_compressed()
        verify_sqlite()
        verify_hygiene()
    except (OSError, sqlite3.Error, VerificationError) as exc:
        print(f"Fixture verification failed: {exc}", file=sys.stderr)
        return 1
    print(f"Fixture verification passed under {ROOT}")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
