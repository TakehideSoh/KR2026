#!/usr/bin/env python3
"""Generate complete all_results.csv from log directories and existing CSV."""

import csv
import os
import re
import glob

BASE = os.path.join(os.path.dirname(__file__), "..")
LOG_BASE = os.path.abspath(os.path.join(BASE, "..", "srip", "isrp"))
OLD_CSV = os.path.join(BASE, "data", "all_results.csv")
OUT_CSV = os.path.join(BASE, "data", "all_results.csv")

HEADER = [
    "col_file", "dat_file", "vertices", "edges", "tokens",
    "solver", "status", "result", "cpu_time_s", "memory_kb",
    "transition_length", "vars", "clauses",
]

# Build instance metadata from existing CSV (col_file, dat_file, vertices, edges, tokens)
# keyed by dat_file stem (e.g. "1-FullIns_3_01")
def load_instance_meta(csv_path):
    meta = {}
    with open(csv_path) as f:
        reader = csv.DictReader(f)
        for row in reader:
            stem = row["dat_file"].replace(".dat", "")
            if stem not in meta:
                meta[stem] = {
                    "col_file": row["col_file"],
                    "dat_file": row["dat_file"],
                    "vertices": row["vertices"],
                    "edges": row["edges"],
                    "tokens": row["tokens"],
                }
    return meta


def parse_tool_log(path):
    """Parse tool.log, return (result, transition_length, vars, clauses, n, k)."""
    result = "UNKNOWN"
    transition_length = ""
    last_vars = ""
    last_clauses = ""
    n = ""  # vertices
    k = ""  # tokens

    try:
        with open(path) as f:
            for line in f:
                if line.startswith("s SATISFIABLE"):
                    result = "YES"
                elif line.startswith("s UNSATISFIABLE"):
                    result = "NO"
                m = re.search(r"vars=(\d+)\s+clauses=(\d+)", line)
                if m:
                    last_vars = m.group(1)
                    last_clauses = m.group(2)
                m2 = re.match(r"c steps=(\d+)", line)
                if m2:
                    transition_length = m2.group(1)
                # Extract n (vertices) and k (tokens) from header line
                if not n:
                    m3 = re.search(r"\bn=(\d+),\s*k=(\d+)", line)
                    if m3:
                        n = m3.group(1)
                        k = m3.group(2)
    except FileNotFoundError:
        pass

    return result, transition_length, last_vars, last_clauses, n, k


def parse_value_log(path):
    """Parse value.log, return (cpu_time_s, memory_kb, is_timeout)."""
    cpu_time = ""
    memory_kb = ""
    is_timeout = False

    try:
        with open(path) as f:
            for line in f:
                if line.startswith("CPUTIME="):
                    cpu_time = line.strip().split("=")[1]
                elif line.startswith("MAXRSS="):
                    memory_kb = line.strip().split("=")[1]
                elif line.startswith("TIMEOUT=true"):
                    is_timeout = True
    except FileNotFoundError:
        pass

    return cpu_time, memory_kb, is_timeout


def dir_to_solver_name(dirname):
    """Convert log directory name to solver name.
    logs-v47-full-op-f -> v47
    logs-v47-full-op-f-a-b -> v47-a-b
    logs-v47-full-op-f-clique -> v47-clique
    logs-v47-full-op-f-a-b-clique2 -> v47-a-b  (strip dataset suffix)
    """
    # Strip -clique2 dataset suffix (not an option, just a dataset indicator)
    if dirname.endswith("-clique2"):
        dirname = dirname[:-len("-clique2")]
    prefix = "logs-v47-full-op-f"
    if dirname == prefix:
        return "v47"
    suffix = dirname[len(prefix):]  # e.g. "-a-b"
    return "v47" + suffix


def normalize_instance_name(name):
    """Normalize instance directory name.
    clique005.col -> clique005_01  (some clique2 dirs use .col naming)
    """
    if re.match(r"clique\d+\.col$", name):
        return name.replace(".col", "_01")
    return name


# Clique2 instances used in the paper: n in {5, 10, ..., 200}
CLIQUE2_INSTANCES = {f"clique{n:03d}_01" for n in range(5, 201, 5)}


def main():
    meta = load_instance_meta(OLD_CSV)

    # Collect non-v47 rows from existing CSV (deduplicated, add empty vars/clauses)
    non_v47_rows = []
    seen = set()  # (solver, dat_file) for deduplication
    with open(OLD_CSV) as f:
        reader = csv.DictReader(f)
        for row in reader:
            if not row["solver"].startswith("v47"):
                key = (row["solver"], row["dat_file"])
                if key in seen:
                    continue
                seen.add(key)
                non_v47_rows.append({
                    **{k: row[k] for k in reader.fieldnames},
                    "vars": "",
                    "clauses": "",
                })

    # Parse all v47 log directories
    v47_rows = []
    v47_seen = set()  # (solver, instance) for deduplication
    # Exclude single-feature variants (v47-a, v47-b) from output
    EXCLUDE_DIRS = {"logs-v47-full-op-f-a", "logs-v47-full-op-f-b"}
    log_dirs = sorted(
        d for d in glob.glob(os.path.join(LOG_BASE, "logs-v47-full-op-f*"))
        if os.path.basename(d) not in EXCLUDE_DIRS
    )

    for log_dir in log_dirs:
        dirname = os.path.basename(log_dir)
        is_clique2_dir = dirname.endswith("-clique2")
        solver = dir_to_solver_name(dirname)

        instances = sorted([
            d for d in os.listdir(log_dir)
            if os.path.isdir(os.path.join(log_dir, d))
        ])

        for raw_inst in instances:
            inst = normalize_instance_name(raw_inst)

            # Skip spurious entries (e.g. col_path)
            if inst == "col_path":
                continue

            # For clique2 dirs, only include official clique2 instances (n<=200)
            if is_clique2_dir and inst not in CLIQUE2_INSTANCES:
                continue

            key = (solver, inst)
            if key in v47_seen:
                continue
            v47_seen.add(key)

            tool_path = os.path.join(log_dir, raw_inst, "tool.log")
            value_path = os.path.join(log_dir, raw_inst, "value.log")

            result, tlen, vars_, clauses_, log_n, log_k = parse_tool_log(tool_path)
            cpu_time, mem_kb, is_timeout = parse_value_log(value_path)

            if is_timeout:
                status = "TIMEOUT"
            elif result in ("YES", "NO"):
                status = "OK"
            else:
                status = "UNKNOWN"

            m = meta.get(inst, {})
            # Use log-derived n/k to fill missing vertices/tokens
            vertices = m.get("vertices", "") or log_n
            tokens = m.get("tokens", "") or log_k
            row = {
                "col_file": m.get("col_file", ""),
                "dat_file": m.get("dat_file", inst + ".dat"),
                "vertices": vertices,
                "edges": m.get("edges", ""),
                "tokens": tokens,
                "solver": solver,
                "status": status,
                "result": result,
                "cpu_time_s": cpu_time,
                "memory_kb": mem_kb,
                "transition_length": tlen,
                "vars": vars_,
                "clauses": clauses_,
            }
            v47_rows.append(row)

    # Build vertices/tokens lookup from v47 rows (keyed by dat_file)
    vt_lookup = {}
    for r in v47_rows:
        dat = r["dat_file"]
        if dat not in vt_lookup and r["vertices"]:
            vt_lookup[dat] = (r["vertices"], r["tokens"])

    # Backfill non-v47 rows with vertices/tokens from v47 logs
    for r in non_v47_rows:
        if not r["vertices"] and r["dat_file"] in vt_lookup:
            r["vertices"], r["tokens"] = vt_lookup[r["dat_file"]]

    # Write output
    all_rows = non_v47_rows + v47_rows
    with open(OUT_CSV, "w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=HEADER)
        writer.writeheader()
        writer.writerows(all_rows)

    # Summary
    solvers = {}
    for r in all_rows:
        s = r["solver"]
        solvers.setdefault(s, {"total": 0, "solved": 0})
        solvers[s]["total"] += 1
        if r["result"] == "YES":
            solvers[s]["solved"] += 1

    print(f"Total rows: {len(all_rows)}")
    print(f"{'Solver':<45} {'Solved':>7} / {'Total':>5}")
    print("-" * 62)
    for s in sorted(solvers.keys()):
        print(f"{s:<45} {solvers[s]['solved']:>7} / {solvers[s]['total']:>5}")


if __name__ == "__main__":
    main()
