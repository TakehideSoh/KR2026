#!/usr/bin/env python3
"""
Generate Table 2: Instances solved only by SRIP (v47) with shortest path.
"""

import csv
from collections import defaultdict
from pathlib import Path

SOLVERS = ['reconfaigeration', 'paris', 'nuasp', 'v47-d1-d2']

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
            if solver not in SOLVERS:
                continue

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
                instance_results[instance][solver] = {
                    'cpu_time': float(row['cpu_time_s']),
                    'transition_length': trans_len,
                    'vertices': row['vertices'],
                    'edges': row['edges'],
                    'tokens': row['tokens'],
                    'col_file': col_file,
                    'dat_file': dat_file,
                }

    return instance_results

def find_unique_wins(instance_results):
    """Find instances where only v47 achieved the shortest path."""
    unique_wins = []

    for instance, solver_results in instance_results.items():
        if 'v47-d1-d2' not in solver_results:
            continue

        v47_data = solver_results['v47-d1-d2']
        if v47_data['transition_length'] is None:
            continue

        # Find minimum transition length among all solvers
        min_length = v47_data['transition_length']
        for solver, data in solver_results.items():
            if data['transition_length'] is not None:
                min_length = min(min_length, data['transition_length'])

        # Check if v47 achieved minimum
        if v47_data['transition_length'] != min_length:
            continue

        # Check if any other solver also achieved minimum
        other_achieved = False
        for solver, data in solver_results.items():
            if solver != 'v47-d1-d2' and data['transition_length'] == min_length:
                other_achieved = True
                break

        if not other_achieved:
            unique_wins.append({
                'instance': instance,
                'cpu_time': v47_data['cpu_time'],
                'transition_length': v47_data['transition_length'],
                'vertices': v47_data['vertices'],
                'col_file': v47_data['col_file'],
                'dat_file': v47_data['dat_file'],
            })

    # Sort by CPU time
    unique_wins.sort(key=lambda x: x['cpu_time'])
    return unique_wins

def generate_latex_table(unique_wins, output_path):
    lines = []
    lines.append(r'\begin{tabular}{l r r r}')
    lines.append(r'\toprule')
    lines.append(r'Instance & $|V|$ & Length & Time (s) \\')
    lines.append(r'\midrule')

    for win in unique_wins:
        instance_name = win['dat_file'].replace('_', r'\_').replace('.dat', '')
        vertices = win['vertices'] if win['vertices'] else '-'
        lines.append(f"{instance_name} & {vertices} & {win['transition_length']} & {win['cpu_time']:.2f} \\\\")

    lines.append(r'\bottomrule')
    lines.append(r'\end{tabular}')

    table_content = '\n'.join(lines)

    with open(output_path, 'w') as f:
        f.write(table_content)

    print(f"Saved: {output_path}")
    print(f"Total unique wins: {len(unique_wins)}")

def main():
    script_dir = Path(__file__).parent
    paper_dir = script_dir.parent

    official_csv = paper_dir / 'data' / 'official_693.csv'
    results_csv = paper_dir / 'data' / 'all_results.csv'
    output_tex = paper_dir / 'tables' / 'table2_unique_wins.tex'

    output_tex.parent.mkdir(parents=True, exist_ok=True)

    print("Loading official benchmark instances...")
    official_instances = load_official_instances(official_csv)
    print(f"  Found {len(official_instances)} instances")

    print("Loading results...")
    instance_results = load_results(results_csv, official_instances)

    print("Finding unique wins...")
    unique_wins = find_unique_wins(instance_results)

    print("\nGenerating LaTeX table...")
    generate_latex_table(unique_wins, str(output_tex))

if __name__ == '__main__':
    main()
