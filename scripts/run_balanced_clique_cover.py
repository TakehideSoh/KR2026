#!/usr/bin/env python3
"""Run the balanced clique cover analyzer.

This wrapper first tries the prebuilt analyzer binary. If it cannot be
executed, it rebuilds the minimal Rust project under ``balanced_rebuild/`` and
then runs the rebuilt binary.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path


def run_command(command: list[str]) -> int | None:
    try:
        completed = subprocess.run(command, check=False)
        return completed.returncode
    except OSError as exc:
        print(f"warning: failed to execute {' '.join(command)}: {exc}", file=sys.stderr)
        return None


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    args = sys.argv[1:]

    candidates = [
        root / "target/debug/analyze_graph_cliques",
        root / "balanced_rebuild/target/release/analyze_graph_cliques",
        root / "balanced_rebuild/target/debug/analyze_graph_cliques",
    ]

    for candidate in candidates:
        if not candidate.exists():
            continue
        result = run_command([str(candidate), *args])
        if result is not None:
            return result

    cargo = shutil.which("cargo")
    manifest = root / "balanced_rebuild/Cargo.toml"
    rebuilt = root / "balanced_rebuild/target/release/analyze_graph_cliques"

    if cargo is None:
        print("error: no runnable balanced analyzer found and cargo is not installed", file=sys.stderr)
        return 1
    if not manifest.exists():
        print(f"error: rebuild manifest not found: {manifest}", file=sys.stderr)
        return 1

    print("info: rebuilding balanced analyzer with cargo", file=sys.stderr)
    build = subprocess.run(
        [cargo, "build", "--manifest-path", str(manifest), "--release"],
        check=False,
    )
    if build.returncode != 0:
        return build.returncode

    result = run_command([str(rebuilt), *args])
    return 1 if result is None else result


if __name__ == "__main__":
    raise SystemExit(main())
