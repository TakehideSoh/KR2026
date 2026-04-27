#!/usr/bin/env python3
"""Parser for v47 solver logs."""

import os
import sys
import re
from pathlib import Path


def load_jobs_mapping(jobs_csv):
    """Load mapping from dat basename to (col_file, dat_file) from jobs CSV."""
    mapping = {}
    if not os.path.exists(jobs_csv):
        return mapping

    with open(jobs_csv, 'r') as f:
        for line in f:
            line = line.strip()
            if not line or ',' not in line:
                continue
            parts = line.split(',')
            if len(parts) >= 2:
                col_file = parts[0].strip()
                dat_file = parts[1].strip()
                # Key is dat basename without extension
                dat_basename = os.path.basename(dat_file)
                dat_key = os.path.splitext(dat_basename)[0]
                mapping[dat_key] = (col_file, dat_file)

    return mapping


def parse_value_log(path):
    """Parse value.log to get CPU time, memory, and status."""
    data = {}
    with open(path, 'r') as f:
        for line in f:
            if '=' in line and not line.startswith('#'):
                key, val = line.strip().split('=', 1)
                data[key] = val

    cpu_time = float(data.get('CPUTIME', 0))
    # Note: v47 may have MAXMM=0, use MAXRSS as fallback
    memory_kb = int(float(data.get('MAXMM', 0)))
    if memory_kb == 0:
        memory_kb = int(float(data.get('MAXRSS', 0)))
    timeout = data.get('TIMEOUT', 'false') == 'true'
    memout = data.get('MEMOUT', 'false') == 'true'

    if timeout:
        status = 'TIMEOUT'
    elif memout:
        status = 'MEMOUT'
    else:
        status = 'OK'

    return cpu_time, memory_kb, status


def parse_tool_log(path):
    """Parse tool.log to get vertices, tokens, result, transition length, and CNF stats."""
    vertices = None
    tokens = None
    result = 'UNKNOWN'
    transition_length = None
    cnf_vars = None
    cnf_clauses = None

    with open(path, 'r') as f:
        for line in f:
            line = line.strip()
            # Parse first line: c SRIP v1.0 - n=30, k=14, ...
            if line.startswith('c SRIP') and 'n=' in line and 'k=' in line:
                match_n = re.search(r'n=(\d+)', line)
                match_k = re.search(r'k=(\d+)', line)
                if match_n:
                    vertices = int(match_n.group(1))
                if match_k:
                    tokens = int(match_k.group(1))
            elif line == 's SATISFIABLE':
                result = 'YES'
            elif line == 's UNSATISFIABLE':
                result = 'NO'
            elif line.startswith('c steps='):
                match = re.search(r'steps=(\d+)', line)
                if match:
                    transition_length = int(match.group(1))
            # Parse step lines for CNF vars/clauses (keep last occurrence)
            elif 'step=' in line and 'vars=' in line and 'clauses=' in line:
                match_v = re.search(r'vars=(\d+)', line)
                match_c = re.search(r'clauses=(\d+)', line)
                if match_v:
                    cnf_vars = int(match_v.group(1))
                if match_c:
                    cnf_clauses = int(match_c.group(1))

    return vertices, tokens, result, transition_length, cnf_vars, cnf_clauses


def get_graph_edges(col_file, benchmark_base=None):
    """Get edges from col file."""
    # Try to find the col file
    if benchmark_base and not os.path.exists(col_file):
        basename = os.path.basename(col_file)
        for root, dirs, files in os.walk(benchmark_base):
            if basename in files:
                col_file = os.path.join(root, basename)
                break

    if not os.path.exists(col_file):
        return None

    with open(col_file, 'r') as f:
        for line in f:
            if line.startswith('p '):
                parts = line.strip().split()
                if len(parts) >= 3:
                    return int(parts[2])
    return None


def parse_log_dir(log_dir, jobs_mapping, benchmark_base=None, solver_name='v47'):
    """Parse a single log directory and return CSV row data."""
    value_path = os.path.join(log_dir, 'value.log')
    tool_path = os.path.join(log_dir, 'tool.log')

    if not os.path.exists(value_path) or not os.path.exists(tool_path):
        return None

    cpu_time, memory_kb, status = parse_value_log(value_path)
    vertices, tokens, result, transition_length, cnf_vars, cnf_clauses = parse_tool_log(tool_path)

    # Get dat key from directory name
    dir_name = os.path.basename(log_dir)
    dat_key = dir_name  # Directory name is the dat basename without extension

    # Look up file paths from jobs mapping
    col_file = ''
    dat_file = ''
    if dat_key in jobs_mapping:
        col_file, dat_file = jobs_mapping[dat_key]

    # Get edges from col file
    edges = None
    if col_file:
        edges = get_graph_edges(col_file, benchmark_base)

    # Extract just filenames
    col_basename = os.path.basename(col_file) if col_file else ''
    dat_basename = os.path.basename(dat_file) if dat_file else ''

    return {
        'col_file': col_basename,
        'dat_file': dat_basename,
        'vertices': vertices if vertices else '',
        'edges': edges if edges else '',
        'tokens': tokens if tokens else '',
        'solver': solver_name,
        'status': status,
        'result': result,
        'cpu_time_s': cpu_time,
        'memory_kb': memory_kb,
        'transition_length': transition_length if transition_length is not None else '',
        'cnf_vars': cnf_vars if cnf_vars is not None else '',
        'cnf_clauses': cnf_clauses if cnf_clauses is not None else ''
    }


def main():
    if len(sys.argv) < 2:
        print("Usage: parse_v47.py <logs_dir> [jobs_csv] [benchmark_base] [solver_name]", file=sys.stderr)
        sys.exit(1)

    logs_dir = sys.argv[1]
    jobs_csv = sys.argv[2] if len(sys.argv) > 2 else 'jobs_official_693.csv'
    benchmark_base = sys.argv[3] if len(sys.argv) > 3 else 'benchmark'
    solver_name = sys.argv[4] if len(sys.argv) > 4 else 'v47'

    # Load jobs mapping
    jobs_mapping = load_jobs_mapping(jobs_csv)

    # Print CSV header
    print("col_file,dat_file,vertices,edges,tokens,solver,status,result,cpu_time_s,memory_kb,transition_length,cnf_vars,cnf_clauses")

    # Parse each subdirectory
    for entry in sorted(os.listdir(logs_dir)):
        log_dir = os.path.join(logs_dir, entry)
        if os.path.isdir(log_dir):
            row = parse_log_dir(log_dir, jobs_mapping, benchmark_base, solver_name)
            if row:
                print(f"{row['col_file']},{row['dat_file']},{row['vertices']},{row['edges']},"
                      f"{row['tokens']},{row['solver']},{row['status']},{row['result']},"
                      f"{row['cpu_time_s']},{row['memory_kb']},{row['transition_length']},"
                      f"{row['cnf_vars']},{row['cnf_clauses']}")


if __name__ == '__main__':
    main()
