#!/usr/bin/env python3
"""
Generate Table 3: Breakdown by vertex count (isShortest metric).
"""

import csv
from collections import defaultdict
from pathlib import Path

SOLVERS = ['reconfaigeration', 'paris', 'nuasp', 'v47-d1-d2']
SOLVER_LABELS = {
    'reconfaigeration': r'\reconf',
    'paris': r'\paris',
    'nuasp': r'\nuasp',
    'v47-d1-d2': r'\solver',
}

# Vertex count bins
BINS = [
    (0, 100, '$\\leq$100'),
    (101, 500, '101--500'),
    (501, 1000, '501--1000'),
    (1001, 5000, '1001--5000'),
    (5001, float('inf'), '$>$5000'),
]

def load_official_instances(filepath):
    instances = set()
    with open(filepath, 'r') as f:
        for line in f:
            parts = line.strip().split(',')
            if len(parts) >= 2:
                col_file = parts[0].split('/')[-1]
                dat_file = parts[1].split('/')[-1]
                instances.add((col_file, dat_file))
    return instances

def load_results(filepath, official_instances):
    instance_results = defaultdict(dict)

    with open(filepath, 'r') as f:
        reader = csv.DictReader(f)
        for row in reader:
            solver = row['solver']

            col_file = row['col_file']
            dat_file = row['dat_file']
            instance = (col_file, dat_file)

            if instance not in official_instances:
                continue

            result = row['result']
            if result in ('YES', 'NO'):
                trans_len = row['transition_length']
                if trans_len and trans_len.strip():
                    trans_len = int(trans_len)
                else:
                    trans_len = None

                vertices = row['vertices']
                if vertices and vertices.strip():
                    vertices = int(vertices)
                else:
                    vertices = None

                instance_results[instance][solver] = {
                    'transition_length': trans_len,
                    'vertices': vertices,
                }
            elif 'vertices' not in instance_results[instance]:
                # Store vertices info even for unsolved
                vertices = row['vertices']
                if vertices and vertices.strip():
                    instance_results[instance]['_vertices'] = int(vertices)

    return instance_results

def compute_stats_by_bin(instance_results):
    """Compute isShortest counts by vertex bin."""
    # Initialize counts
    bin_counts = {label: {s: 0 for s in SOLVERS} for _, _, label in BINS}
    bin_totals = {label: 0 for _, _, label in BINS}

    for instance, solver_results in instance_results.items():
        # Get vertices for this instance
        vertices = None
        for solver in SOLVERS:
            if solver in solver_results and solver_results[solver].get('vertices'):
                vertices = solver_results[solver]['vertices']
                break
        if vertices is None and '_vertices' in solver_results:
            vertices = solver_results['_vertices']

        if vertices is None:
            continue

        # Find bin
        bin_label = None
        for low, high, label in BINS:
            if low <= vertices <= high:
                bin_label = label
                break

        if bin_label is None:
            continue

        bin_totals[bin_label] += 1

        # Find minimum transition length across compared solvers
        valid_lengths = []
        for solver in SOLVERS:
            if solver in solver_results:
                tl = solver_results[solver].get('transition_length')
                if tl is not None:
                    valid_lengths.append(tl)

        if not valid_lengths:
            continue

        min_length = min(valid_lengths)

        # Count only display solvers achieving minimum
        for solver in SOLVERS:
            if solver in solver_results:
                tl = solver_results[solver].get('transition_length')
                if tl == min_length:
                    bin_counts[bin_label][solver] += 1

    return bin_counts, bin_totals

def generate_latex_table(bin_counts, bin_totals, output_path):
    lines = []
    lines.append(r'\begin{table}[t]')
    lines.append(r'\centering')
    lines.append(r'\caption{Breakdown by vertex count (\#best).}')
    lines.append(r'\label{tab:vertices}')
    lines.append(r'\begin{tabular}{l r r r r r}')
    lines.append(r'\toprule')

    header = r'$|V|$ & \#Inst'
    for solver in SOLVERS:
        header += f' & {SOLVER_LABELS[solver]}'
    header += r' \\'
    lines.append(header)
    lines.append(r'\midrule')

    for _, _, label in BINS:
        total = bin_totals[label]
        if total == 0:
            continue
        row = f'{label} & {total}'
        # Find max value for this row
        counts = [bin_counts[label][solver] for solver in SOLVERS]
        max_cnt = max(counts)
        for solver in SOLVERS:
            cnt = bin_counts[label][solver]
            if cnt == max_cnt:
                row += f' & \\textbf{{{cnt}}}'
            else:
                row += f' & {cnt}'
        row += r' \\'
        lines.append(row)

    lines.append(r'\bottomrule')
    lines.append(r'\end{tabular}')
    lines.append(r'\end{table}')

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
    output_tex = paper_dir / 'tables' / 'table3_vertices.tex'

    output_tex.parent.mkdir(parents=True, exist_ok=True)

    print("Loading official benchmark instances...")
    official_instances = load_official_instances(official_csv)
    print(f"  Found {len(official_instances)} instances")

    print("Loading results...")
    instance_results = load_results(results_csv, official_instances)

    print("Computing stats by vertex bin...")
    bin_counts, bin_totals = compute_stats_by_bin(instance_results)

    print("\nGenerating LaTeX table...")
    generate_latex_table(bin_counts, bin_totals, str(output_tex))

if __name__ == '__main__':
    main()
