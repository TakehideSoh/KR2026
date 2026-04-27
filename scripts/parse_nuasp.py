#!/usr/bin/env python3
"""Parser for nuasp solver logs."""

import os
import sys
import re
from pathlib import Path


def parse_values_log(path):
    """Parse values.log to get CPU time, memory, and status."""
    data = {}
    with open(path, 'r') as f:
        for line in f:
            if '=' in line and not line.startswith('#'):
                key, val = line.strip().split('=', 1)
                data[key] = val

    cpu_time = float(data.get('CPUTIME', 0))
    memory_kb = int(float(data.get('MAXMM', 0)))
    timeout = data.get('TIMEOUT', 'false') == 'true'
    memout = data.get('MEMOUT', 'false') == 'true'

    if timeout:
        status = 'TIMEOUT'
    elif memout:
        status = 'MEMOUT'
    else:
        status = 'OK'

    return cpu_time, memory_kb, status


def parse_output_log(path):
    """Parse output.log to get file paths, result, and transition length."""
    col_file = None
    dat_file = None
    result = 'UNKNOWN'
    transition_length = None
    tokens = 0

    with open(path, 'r') as f:
        for line in f:
            line = line.strip()
            if line.startswith('c ') and '.col' in line:
                col_file = line[2:].strip()
            elif line.startswith('c ') and '.dat' in line:
                dat_file = line[2:].strip()
            elif line.startswith('s '):
                # Count tokens in source state
                tokens = len(line.split()) - 1
            elif line == 'a YES':
                result = 'YES'
            elif line == 'a NO':
                result = 'NO'
            elif 'UNKNOWN' in line:
                result = 'UNKNOWN'
            elif line.startswith('c Step:'):
                match = re.search(r'Step:\s*(\d+)', line)
                if match:
                    transition_length = int(match.group(1))

    return col_file, dat_file, result, transition_length, tokens


def get_graph_info(col_file, benchmark_base=None):
    """Get vertices and edges from col file."""
    # Try to find the col file
    if benchmark_base and not os.path.exists(col_file):
        # Try relative path based on benchmark base
        basename = os.path.basename(col_file)
        for root, dirs, files in os.walk(benchmark_base):
            if basename in files:
                col_file = os.path.join(root, basename)
                break

    if not os.path.exists(col_file):
        return None, None

    with open(col_file, 'r') as f:
        for line in f:
            if line.startswith('p '):
                parts = line.strip().split()
                if len(parts) >= 3:
                    return int(parts[1]), int(parts[2])
    return None, None


def parse_log_dir(log_dir, benchmark_base=None):
    """Parse a single log directory and return CSV row data."""
    values_path = os.path.join(log_dir, 'values.log')
    output_path = os.path.join(log_dir, 'output.log')

    if not os.path.exists(values_path) or not os.path.exists(output_path):
        return None

    cpu_time, memory_kb, status = parse_values_log(values_path)
    col_file, dat_file, result, transition_length, tokens = parse_output_log(output_path)

    if col_file is None:
        return None

    vertices, edges = get_graph_info(col_file, benchmark_base)

    # Extract just filenames
    col_basename = os.path.basename(col_file) if col_file else ''
    dat_basename = os.path.basename(dat_file) if dat_file else ''

    return {
        'col_file': col_basename,
        'dat_file': dat_basename,
        'vertices': vertices if vertices else '',
        'edges': edges if edges else '',
        'tokens': tokens,
        'solver': 'nuasp',
        'status': status,
        'result': result,
        'cpu_time_s': cpu_time,
        'memory_kb': memory_kb,
        'transition_length': transition_length if transition_length else ''
    }


def main():
    if len(sys.argv) < 2:
        print("Usage: parse_nuasp.py <logs_dir> [benchmark_base]", file=sys.stderr)
        sys.exit(1)

    logs_dir = sys.argv[1]
    benchmark_base = sys.argv[2] if len(sys.argv) > 2 else 'benchmark'

    # Print CSV header
    print("col_file,dat_file,vertices,edges,tokens,solver,status,result,cpu_time_s,memory_kb,transition_length")

    # Parse each subdirectory
    for entry in sorted(os.listdir(logs_dir)):
        log_dir = os.path.join(logs_dir, entry)
        if os.path.isdir(log_dir):
            row = parse_log_dir(log_dir, benchmark_base)
            if row:
                print(f"{row['col_file']},{row['dat_file']},{row['vertices']},{row['edges']},"
                      f"{row['tokens']},{row['solver']},{row['status']},{row['result']},"
                      f"{row['cpu_time_s']},{row['memory_kb']},{row['transition_length']}")


if __name__ == '__main__':
    main()
