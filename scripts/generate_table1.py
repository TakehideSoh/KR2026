#!/usr/bin/env python3
"""
Generate Table 1: Comparison with state-of-the-art solvers.
"""

import csv
import statistics
from pathlib import Path

# Configuration
TIMEOUT = 1800
SOLVERS = {
    'v47-d1-d2': {'label': r'\solver', 'paradigm': 'SAT-BMC (incremental)', 'cite': ''},
    'nuasp': {'label': 'NUASP', 'paradigm': 'ASP-BMC', 'cite': r'~\cite{nuasp}'},
    'paris': {'label': 'PARIS', 'paradigm': 'AI Planning base', 'cite': r'~\cite{paris}'},
    'reconfaigeration': {'label': 'Reconfaigeration', 'paradigm': 'SAT-based', 'cite': r'~\cite{reconf}'},
}
SOLVER_ORDER = ['reconfaigeration', 'paris', 'nuasp', 'v47-d1-d2']

def load_official_instances(filepath):
    """Load the official 693 benchmark instances."""
    instances = set()
    with open(filepath, 'r') as f:
        for line in f:
            parts = line.strip().split(',')
            if len(parts) >= 2:
                col_file = parts[0].split('/')[-1]
                dat_file = parts[1].split('/')[-1]
                instances.add((col_file, dat_file))
    return instances

def load_results(filepath, official_instances, solvers):
    """Load results from CSV, filtered to official instances."""
    from collections import defaultdict

    # First pass: collect all results per instance
    instance_results = defaultdict(dict)
    solver_status = {s: {'timeout': 0, 'na': 0} for s in solvers}

    with open(filepath, 'r') as f:
        reader = csv.DictReader(f)
        for row in reader:
            solver = row['solver']
            if solver not in solvers:
                continue

            col_file = row['col_file']
            dat_file = row['dat_file']
            instance = (col_file, dat_file)

            if instance not in official_instances:
                continue

            status = row['status']
            result = row['result']
            cpu_time = row['cpu_time_s']
            trans_len = row['transition_length']

            if result in ('YES', 'NO'):
                if trans_len and trans_len.strip():
                    trans_len = int(trans_len)
                else:
                    trans_len = None
                instance_results[instance][solver] = {
                    'cpu_time': float(cpu_time),
                    'transition_length': trans_len
                }
            elif status == 'TIMEOUT':
                solver_status[solver]['timeout'] += 1
            else:
                solver_status[solver]['na'] += 1

    # Second pass: compute isShortest
    stats = {s: {'solved': 0, 'timeout': solver_status[s]['timeout'],
                 'na': solver_status[s]['na'], 'times': []} for s in solvers}

    for instance, solver_results in instance_results.items():
        # Find minimum transition length
        valid_lengths = []
        for solver, data in solver_results.items():
            if data['transition_length'] is not None:
                valid_lengths.append(data['transition_length'])

        if not valid_lengths:
            continue

        min_length = min(valid_lengths)

        # Count solvers that achieved minimum (ties count for all)
        for solver, data in solver_results.items():
            if data['transition_length'] == min_length:
                stats[solver]['solved'] += 1
                stats[solver]['times'].append(data['cpu_time'])

    return stats

def generate_latex_table(stats, output_path):
    """Generate LaTeX table."""
    lines = []
    lines.append(r'\begin{tabular}{l l r r}')
    lines.append(r'\toprule')
    lines.append(r'Solver & Paradigm & isShortest & Median time (s) \\')
    lines.append(r'\midrule')

    for solver in SOLVER_ORDER:
        config = SOLVERS[solver]
        s = stats[solver]
        median = statistics.median(s['times']) if s['times'] else 0

        label = config['label'] + config['cite']
        lines.append(f"{label} & {config['paradigm']} & {s['solved']} & {median:.2f} \\\\")

    lines.append(r'\bottomrule')
    lines.append(r'\end{tabular}')

    table_content = '\n'.join(lines)

    with open(output_path, 'w') as f:
        f.write(table_content)

    print(f"Saved: {output_path}")
    print()
    print(table_content)

def main():
    script_dir = Path(__file__).parent
    paper_dir = script_dir.parent

    official_csv = paper_dir / 'data' / 'official_693.csv'
    results_csv = paper_dir / 'data' / 'all_results.csv'
    output_tex = paper_dir / 'tables' / 'table1_sota.tex'

    # Ensure output directory exists
    output_tex.parent.mkdir(parents=True, exist_ok=True)

    print("Loading official benchmark instances...")
    official_instances = load_official_instances(official_csv)
    print(f"  Found {len(official_instances)} instances")

    print("Loading results...")
    stats = load_results(results_csv, official_instances, SOLVERS.keys())

    for solver in SOLVER_ORDER:
        s = stats[solver]
        total = s['solved'] + s['timeout'] + s['na']
        print(f"  {solver}: {s['solved']} solved, {s['timeout']} T.O., {s['na']} N.A. (total: {total})")

    print("\nGenerating LaTeX table...")
    generate_latex_table(stats, str(output_tex))

if __name__ == '__main__':
    main()
