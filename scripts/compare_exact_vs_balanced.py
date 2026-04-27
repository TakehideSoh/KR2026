#!/usr/bin/env python3
"""Compare exact minimum clique partition against balanced clique cover.

This script discovers benchmark `.col` files, runs the exact OR-Tools solver
under `runsolver -W`, runs the existing Rust balanced clique cover analyzer,
and writes a CSV summary plus per-instance logs.
"""

from __future__ import annotations

import argparse
import csv
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path


@dataclass
class HeaderInfo:
    num_vertices: int
    num_edges: int


@dataclass
class RunResult:
    return_code: int
    timed_out: bool
    wall_time_sec: float | None


def parse_args() -> argparse.Namespace:
    repo_root = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(
        description=(
            "Run exact clique partition and balanced clique cover sequentially "
            "under runsolver, then compare the results."
        )
    )
    parser.add_argument(
        "--benchmark-root",
        type=Path,
        default=repo_root / "benchmark/instances/2022benchmark/benchmark",
        help="Root directory containing benchmark .col files.",
    )
    parser.add_argument(
        "--max-vertices",
        type=int,
        default=100,
        help="Only include instances with number of vertices <= this value.",
    )
    parser.add_argument(
        "--time-limit",
        type=int,
        default=60,
        help="runsolver wall-clock limit in seconds.",
    )
    parser.add_argument(
        "--workers",
        type=int,
        default=0,
        help="Worker count passed to the exact CP-SAT solver.",
    )
    parser.add_argument(
        "--output-dir",
        type=Path,
        default=repo_root
        / "supplementary/exact_vs_balanced_outputs/exact_vs_balanced_n100_rerun",
        help="Directory where logs and the summary CSV are written.",
    )
    parser.add_argument(
        "--balanced-bin",
        type=Path,
        default=repo_root / "target/debug/analyze_graph_cliques",
        help="Path to the prebuilt balanced clique cover analyzer binary.",
    )
    parser.add_argument(
        "--exact-script",
        type=Path,
        default=repo_root / "scripts/solve_min_clique_partition.py",
        help="Path to the exact clique partition Python script.",
    )
    return parser.parse_args()


def parse_header(path: Path) -> HeaderInfo:
    with path.open("r", encoding="utf-8") as handle:
        for raw_line in handle:
            line = raw_line.strip()
            if not line or line.startswith("c"):
                continue

            parts = line.split()
            if parts[0] != "p":
                continue

            if len(parts) == 3:
                return HeaderInfo(num_vertices=int(parts[1]), num_edges=int(parts[2]))
            if len(parts) >= 4 and parts[1] == "edge":
                return HeaderInfo(num_vertices=int(parts[2]), num_edges=int(parts[3]))
            raise ValueError(f"Unsupported problem line in '{path}': {line}")

    raise ValueError(f"No problem line found in '{path}'")


def discover_instances(benchmark_root: Path, max_vertices: int) -> list[tuple[Path, HeaderInfo]]:
    discovered: list[tuple[Path, HeaderInfo]] = []
    for path in sorted(benchmark_root.rglob("*.col")):
        header = parse_header(path)
        if header.num_vertices <= max_vertices:
            discovered.append((path, header))
    return discovered


def sanitized_name(path: Path, root: Path) -> str:
    relative = path.relative_to(root)
    return str(relative.with_suffix("")).replace("/", "__")


def parse_runsolver_watch(path: Path) -> tuple[bool, float | None]:
    if not path.exists():
        return False, None

    timed_out = False
    wall_time_sec = None
    used_re = re.compile(r"runsolver used ([0-9.]+) second")

    with path.open("r", encoding="utf-8", errors="replace") as handle:
        for line in handle:
            lower = line.lower()
            if "maximum wall clock time exceeded" in lower:
                timed_out = True
            match = used_re.search(line)
            if match:
                wall_time_sec = float(match.group(1))

    return timed_out, wall_time_sec


def run_with_runsolver(
    command: list[str],
    out_path: Path,
    watch_path: Path,
    wall_limit: int,
) -> RunResult:
    runsolver = shutil.which("runsolver")
    if runsolver is None:
        raise RuntimeError("runsolver was not found in PATH")

    out_path.parent.mkdir(parents=True, exist_ok=True)
    watch_path.parent.mkdir(parents=True, exist_ok=True)

    completed = subprocess.run(
        [runsolver, "-W", str(wall_limit), "-w", str(watch_path), "-o", str(out_path), *command],
        check=False,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        text=True,
    )
    timed_out, wall_time_sec = parse_runsolver_watch(watch_path)
    return RunResult(
        return_code=completed.returncode,
        timed_out=timed_out,
        wall_time_sec=wall_time_sec,
    )


def parse_key_value_output(path: Path) -> dict[str, str]:
    result: dict[str, str] = {}
    if not path.exists():
        return result

    with path.open("r", encoding="utf-8", errors="replace") as handle:
        for raw_line in handle:
            line = raw_line.strip()
            if ": " not in line:
                continue
            key, value = line.split(": ", 1)
            result[key] = value
    return result


def parse_balanced_output(path: Path) -> dict[str, str]:
    if not path.exists():
        return {}

    rows = [
        line.strip()
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines()
        if line.strip()
    ]
    if len(rows) < 2:
        return {}

    header = rows[0].split(",")
    values = rows[-1].split(",")
    return dict(zip(header, values))


def main() -> int:
    args = parse_args()

    if not args.exact_script.exists():
        print(f"error: exact script not found: {args.exact_script}", file=sys.stderr)
        return 1
    if not args.balanced_bin.exists():
        print(f"error: balanced analyzer not found: {args.balanced_bin}", file=sys.stderr)
        return 1

    instances = discover_instances(args.benchmark_root, args.max_vertices)
    if not instances:
        print("error: no instances matched the requested filter", file=sys.stderr)
        return 1

    output_dir = args.output_dir.resolve()
    exact_out_dir = output_dir / "exact"
    balanced_out_dir = output_dir / "balanced"
    summary_path = output_dir / "summary.csv"
    output_dir.mkdir(parents=True, exist_ok=True)

    rows: list[dict[str, str | int | float]] = []
    exact_internal_limit = max(1, args.time_limit - 1)

    print(f"instances: {len(instances)}", file=sys.stderr)
    print(f"summary: {summary_path}", file=sys.stderr)

    for index, (path, header) in enumerate(instances, start=1):
        label = sanitized_name(path, args.benchmark_root.resolve())
        relative = path.relative_to(args.benchmark_root.resolve())
        print(f"[{index}/{len(instances)}] {relative}", file=sys.stderr)

        exact_out = exact_out_dir / f"{label}.out"
        exact_watch = exact_out_dir / f"{label}.watch"
        balanced_out = balanced_out_dir / f"{label}.out"
        balanced_watch = balanced_out_dir / f"{label}.watch"

        exact_run = run_with_runsolver(
            command=[
                sys.executable,
                str(args.exact_script),
                str(path),
                "--time-limit",
                str(exact_internal_limit),
                "--workers",
                str(args.workers),
                "--print-cliques",
            ],
            out_path=exact_out,
            watch_path=exact_watch,
            wall_limit=args.time_limit,
        )
        exact_data = parse_key_value_output(exact_out)

        balanced_run = run_with_runsolver(
            command=[str(args.balanced_bin), "--csv", str(path)],
            out_path=balanced_out,
            watch_path=balanced_watch,
            wall_limit=args.time_limit,
        )
        balanced_data = parse_balanced_output(balanced_out)

        exact_cliques = exact_data.get("clique_count", "")
        balanced_cliques = balanced_data.get("cliques", "")

        gap = ""
        if exact_cliques and balanced_cliques:
            gap = int(balanced_cliques) - int(exact_cliques)

        rows.append(
            {
                "instance": str(relative),
                "vertices": header.num_vertices,
                "edges": header.num_edges,
                "exact_status": exact_data.get("solver_status", "NO_OUTPUT"),
                "exact_optimality_proven": exact_data.get("optimality_proven", ""),
                "exact_clique_count": exact_cliques,
                "exact_best_lower_bound": exact_data.get("best_proved_lower_bound", ""),
                "exact_wall_time_sec": exact_data.get("wall_time_sec", ""),
                "exact_runsolver_wall_time_sec": exact_run.wall_time_sec or "",
                "exact_timed_out": str(exact_run.timed_out).lower(),
                "balanced_clique_count": balanced_cliques,
                "balanced_ratio": balanced_data.get("ratio", ""),
                "balanced_wall_time_sec": balanced_run.wall_time_sec or "",
                "balanced_timed_out": str(balanced_run.timed_out).lower(),
                "balanced_minus_exact": gap,
                "exact_output": str(exact_out.relative_to(output_dir)),
                "balanced_output": str(balanced_out.relative_to(output_dir)),
            }
        )

    fieldnames = [
        "instance",
        "vertices",
        "edges",
        "exact_status",
        "exact_optimality_proven",
        "exact_clique_count",
        "exact_best_lower_bound",
        "exact_wall_time_sec",
        "exact_runsolver_wall_time_sec",
        "exact_timed_out",
        "balanced_clique_count",
        "balanced_ratio",
        "balanced_wall_time_sec",
        "balanced_timed_out",
        "balanced_minus_exact",
        "exact_output",
        "balanced_output",
    ]
    with summary_path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=fieldnames)
        writer.writeheader()
        writer.writerows(rows)

    print(f"wrote {summary_path}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
