#!/usr/bin/env python3
"""Generate deterministic, sanitized JSONL rollout data for local benchmarks.

The generator intentionally uses only synthetic identifiers and text. It does
not read from the local Codex directory and it never makes network requests.
The optional Zstandard output is written as valid RFC 8878 raw (uncompressed)
blocks so the script remains usable without third-party Python packages.
"""

from __future__ import annotations

import argparse
import json
import random
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Iterable


DEFAULT_COUNT = 10_000
DEFAULT_SEED = 20260503
BLOCK_SIZE = 128 * 1024
BASE_TIME = datetime(2026, 5, 3, tzinfo=timezone.utc)

_WORDS = (
    "alpha",
    "bravo",
    "charlie",
    "delta",
    "echo",
    "foxtrot",
    "golf",
    "hotel",
    "india",
    "juliet",
    "kilo",
    "lima",
)


def _event_record(index: int, rng: random.Random) -> dict[str, object]:
    """Return one canonical-looking synthetic rollout record."""

    event_id = f"stress-event-{index:08d}"
    timestamp = (BASE_TIME + timedelta(seconds=index)).isoformat().replace("+00:00", "Z")
    session_id = "stress-session-0001"
    word = _WORDS[rng.randrange(len(_WORDS))]
    base: dict[str, object] = {
        "id": event_id,
        "timestamp": timestamp,
        "session_id": session_id,
    }

    family = index if index < 12 else 12 + ((index - 12) % 10)
    if family == 0:
        base.update(
            {
                "type": "session_meta",
                "payload": {
                    "session_id": session_id,
                    "source": "synthetic-stress-fixture",
                    "title": "Deterministic stress session",
                    "sequence": 0,
                },
            }
        )
    elif family == 1:
        base.update(
            {
                "type": "turn_context",
                "payload": {
                    "turn_id": "stress-turn-0001",
                    "cwd": "/<USER_HOME>/workspace/demo-app",
                    "sequence": 1,
                },
            }
        )
    elif family == 2:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "user",
                    "content": [{"type": "text", "text": f"Synthetic request {word}"}],
                },
            }
        )
    elif family == 3:
        base.update(
            {
                "type": "response_item",
                "payload": {"type": "reasoning", "summary": f"Synthetic reasoning sample {word}"},
            }
        )
    elif family == 4:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "function_call",
                    "name": "exec_command",
                    "call_id": f"stress-call-{index:08d}",
                    "arguments": json.dumps(
                        {"cmd": "printf synthetic", "workdir": "/<USER_HOME>/workspace/demo-app"},
                        sort_keys=True,
                        separators=(",", ":"),
                    ),
                },
            }
        )
    elif family == 5:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "function_call_output",
                    "call_id": f"stress-call-{index - 1:08d}",
                    "output": f"synthetic output {word}",
                },
            }
        )
    elif family == 6:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "custom_tool_call",
                    "name": "apply_patch",
                    "call_id": f"stress-call-{index:08d}",
                    "input": f"*** Begin Patch\n*** Update File: demo/{word}.txt\n*** End Patch",
                },
            }
        )
    elif family == 7:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "custom_tool_call_output",
                    "call_id": f"stress-call-{index - 1:08d}",
                    "output": "patch applied in synthetic workspace",
                },
            }
        )
    elif family == 8:
        base.update(
            {
                "type": "token_usage_record",
                "payload": {
                    "input_tokens": 40 + (index % 17),
                    "output_tokens": 20 + (index % 11),
                    "total_tokens": 60 + (index % 28),
                },
            }
        )
    elif family == 9:
        base.update(
            {
                "type": "event_msg",
                "payload": {"type": "item_completed", "item_id": event_id, "status": "completed"},
            }
        )
    elif family == 10:
        base.update(
            {
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "input_tokens": 40 + (index % 17),
                    "output_tokens": 20 + (index % 11),
                },
            }
        )
    elif family == 11:
        base.update(
            {"type": "event_msg", "payload": {"type": "task_complete", "status": "completed"}}
        )
    elif family == 12:
        base.update(
            {
                "type": "event_msg",
                "payload": {"type": "task_started", "task_id": f"stress-task-{index:08d}"},
            }
        )
    elif family == 13:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "content": [{"type": "text", "text": f"Synthetic result {word}"}],
                },
            }
        )
    elif family == 14:
        base.update(
            {
                "type": "event_msg",
                "payload": {"type": "item_completed", "item_id": event_id},
            }
        )
    elif family == 15:
        base.update(
            {"type": "world_state", "payload": {"state": "stable", "revision": index}}
        )
    elif family == 16:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "agent_message",
                    "agent_id": "stress-agent-0001",
                    "content": f"Synthetic worker note {word}",
                },
            }
        )
    elif family == 17:
        base.update(
            {
                "type": "event_msg",
                "payload": {"type": "token_count", "total_tokens": 60 + (index % 28)},
            }
        )
    elif family == 18:
        base.update(
            {
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "content": [{"type": "text", "text": "Synthetic checkpoint"}],
                },
            }
        )
    elif family == 19:
        base.update(
            {"type": "event_msg", "payload": {"type": "task_complete", "status": "completed"}}
        )
    elif family == 20:
        base.update(
            {
                "type": "token_usage_record",
                "payload": {
                    "input_tokens": 45 + (index % 13),
                    "output_tokens": 25 + (index % 9),
                    "total_tokens": 70 + (index % 22),
                },
            }
        )
    return base


def _jsonl_bytes(count: int, seed: int) -> bytes:
    rng = random.Random(seed)
    lines = (
        json.dumps(_event_record(index, rng), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
        for index in range(count)
    )
    return ("\n".join(lines) + "\n").encode("utf-8")


def _write_raw_zstandard(data: bytes, target: Path) -> None:
    """Write a valid single-frame Zstandard stream using raw blocks."""

    with target.open("wb") as output:
        output.write(b"\x28\xb5\x2f\xfd")
        # FCS flag 11, single segment, no checksum, no dictionary.
        output.write(b"\xe0")
        output.write(len(data).to_bytes(8, "little"))
        if not data:
            output.write((1).to_bytes(3, "little"))
            return
        offset = 0
        while offset < len(data):
            end = min(offset + BLOCK_SIZE, len(data))
            block = data[offset:end]
            last = 1 if end == len(data) else 0
            header = (len(block) << 3) | last
            output.write(header.to_bytes(3, "little"))
            output.write(block)
            offset = end


def _write_jsonl(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("wb") as output:
        output.write(data)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--count", type=int, default=DEFAULT_COUNT, help="number of JSONL events")
    parser.add_argument("--seed", type=int, default=DEFAULT_SEED, help="deterministic random seed")
    parser.add_argument("--out-dir", type=Path, required=True, help="directory for generated fixtures")
    parser.add_argument("--zst", action="store_true", help="also write a .jsonl.zst stream")
    return parser


def main(argv: Iterable[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.count < 1:
        print("--count must be a positive integer", file=sys.stderr)
        return 2
    args.out_dir.mkdir(parents=True, exist_ok=True)
    data = _jsonl_bytes(args.count, args.seed)
    jsonl_path = args.out_dir / f"stress-{args.count}.jsonl"
    _write_jsonl(jsonl_path, data)
    print(f"wrote {jsonl_path} ({args.count} events, seed={args.seed})")
    if args.zst:
        zst_path = args.out_dir / f"stress-{args.count}.jsonl.zst"
        _write_raw_zstandard(data, zst_path)
        print(f"wrote {zst_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
