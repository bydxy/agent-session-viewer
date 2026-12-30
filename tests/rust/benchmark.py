#!/usr/bin/env python3
"""Run empirical release benchmarks against agent-cli on 10k and 100k synthetic fixtures."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path


def repo_root() -> Path:
    return Path(__file__).resolve().parents[2]


def tree_hashes(root: Path) -> dict[str, str]:
    digests: dict[str, str] = {}
    for path in sorted(root.rglob("*")):
        if path.is_file():
            digests[str(path.relative_to(root))] = hashlib.sha256(path.read_bytes()).hexdigest()
    return digests


def run_timed(cmd: list[str], env: dict[str, str]) -> dict[str, object]:
    import threading

    start = time.perf_counter()
    if os.name == "nt":
        proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
        peak_rss_bytes = 0
        done_event = threading.Event()

        def sample_rss() -> None:
            nonlocal peak_rss_bytes
            try:
                import ctypes
                from ctypes import wintypes

                class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
                    _fields_ = [
                        ("cb", wintypes.DWORD),
                        ("PageFaultCount", wintypes.DWORD),
                        ("PeakWorkingSetSize", ctypes.c_size_t),
                        ("WorkingSetSize", ctypes.c_size_t),
                        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                        ("QuotaPagedPoolUsage", ctypes.c_size_t),
                        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                        ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                        ("PagefileUsage", ctypes.c_size_t),
                        ("PeakPagefileUsage", ctypes.c_size_t),
                    ]

                psapi = ctypes.WinDLL("psapi")
                counters = PROCESS_MEMORY_COUNTERS()
                counters.cb = ctypes.sizeof(PROCESS_MEMORY_COUNTERS)
                while not done_event.is_set():
                    if psapi.GetProcessMemoryInfo(proc._handle, ctypes.byref(counters), counters.cb):
                        peak_rss_bytes = max(peak_rss_bytes, int(counters.PeakWorkingSetSize))
                    time.sleep(0.01)
                if psapi.GetProcessMemoryInfo(proc._handle, ctypes.byref(counters), counters.cb):
                    peak_rss_bytes = max(peak_rss_bytes, int(counters.PeakWorkingSetSize))
            except Exception:
                pass

        sampler = threading.Thread(target=sample_rss, daemon=True)
        sampler.start()
        stdout, stderr = proc.communicate()
        done_event.set()
        sampler.join(timeout=1.0)
        code = proc.returncode
    else:
        completed = subprocess.run(cmd, capture_output=True, env=env)
        stdout, stderr, code = completed.stdout, completed.stderr, completed.returncode
        peak_rss_bytes = 0

    elapsed_ms = (time.perf_counter() - start) * 1000.0
    if code != 0:
        raise RuntimeError(f"Command failed ({code}): {' '.join(cmd)}\n{stderr.decode('utf-8', 'ignore')}")
    return {
        "elapsed_ms": round(elapsed_ms, 2),
        "peak_rss_mb": round(peak_rss_bytes / (1024 * 1024), 2) if peak_rss_bytes else None,
        "stdout": stdout.decode("utf-8", "ignore").strip(),
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--sizes", nargs="+", type=int, default=[10_000, 100_000])
    parser.add_argument("--skip-build", action="store_true")
    args = parser.parse_args()

    root = repo_root()
    if not args.skip_build:
        build = subprocess.run(
            ["cargo", "build", "--release", "-p", "agent-cli", "--offline"],
            cwd=root,
        )
        if build.returncode != 0:
            return build.returncode

    exe_name = "agent-cli.exe" if os.name == "nt" else "agent-cli"
    cli_bin = root / "target" / "release" / exe_name
    if not cli_bin.is_file():
        raise FileNotFoundError(f"Missing release binary: {cli_bin}")

    generator = root / "fixtures" / "sanitized" / "generate_stress_fixtures.py"
    results = []

    for count in args.sizes:
        with tempfile.TemporaryDirectory(prefix=f"asv-bench-{count}-") as tmp:
            temp_path = Path(tmp)
            codex_home = temp_path / "codex-home"
            out_dir = codex_home / "sessions" / "2026" / "05" / "03"
            db_path = temp_path / "app-data" / "index.sqlite"
            db_path.parent.mkdir(parents=True, exist_ok=True)

            gen = subprocess.run(
                ["python", str(generator), "--count", str(count), "--out-dir", str(out_dir)],
                check=True,
                capture_output=True,
                text=True,
            )
            _ = gen.stdout
            before_hashes = tree_hashes(codex_home)
            rollout_size_bytes = sum(p.stat().st_size for p in codex_home.rglob("*") if p.is_file())

            env = dict(os.environ)
            env["CODEX_HOME"] = str(codex_home)
            env["HOME"] = str(temp_path)
            env["USERPROFILE"] = str(temp_path)

            base_cmd = [str(cli_bin), "--codex-home", str(codex_home), "--index", str(db_path), "--json"]
            scan_res = run_timed([*base_cmd, "scan"], env)
            search_res = run_timed([*base_cmd, "search", "alpha", "--limit", "50"], env)
            stats_res = run_timed([*base_cmd, "stats"], env)
            rebuild_res = run_timed([*base_cmd, "rebuild-index"], env)
            after_hashes = tree_hashes(codex_home)
            if before_hashes != after_hashes:
                raise AssertionError(f"Source CODEX_HOME mutated during benchmark {count}!")

            db_size_bytes = db_path.stat().st_size if db_path.is_file() else 0
            results.append(
                {
                    "events": count,
                    "source_mb": round(rollout_size_bytes / (1024 * 1024), 2),
                    "sqlite_mb": round(db_size_bytes / (1024 * 1024), 2),
                    "scan_ms": scan_res["elapsed_ms"],
                    "scan_peak_rss_mb": scan_res["peak_rss_mb"],
                    "search_ms": search_res["elapsed_ms"],
                    "search_peak_rss_mb": search_res["peak_rss_mb"],
                    "stats_ms": stats_res["elapsed_ms"],
                    "rebuild_ms": rebuild_res["elapsed_ms"],
                    "rebuild_peak_rss_mb": rebuild_res["peak_rss_mb"],
                }
            )

    print(json.dumps({"benchmarks": results}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
