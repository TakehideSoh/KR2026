#!/usr/bin/env python3
"""
Generate Table 7: Ablation study comparing v47 variants (isShortest metric).
Compares v47 (full) with v47-a-b-clique (without d1-d2).
"""

import csv
from collections import defaultdict
from pathlib import Path

# Variants to compare
VARIANTS = ['v47', 'v47-a-b-clique']
VARIANT_LABELS = {
    'v47': 'v47 (full)',
    'v47-a-b-clique': 'v47-a-b-clique',
}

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
            if solver not in VARIANTS:
                continue

            col_file = row['col_file']
            dat_file = row['dat_file']
            instance = (col_file, dat_file)

            if instance not in official_instances:
                continue

            result = row['result']
            status = row['status']

            if result in ('YES', 'NO'):
                trans_len = row['transition_length']
                if trans_len and trans_len.strip():
                    trans_len = int(trans_len)
                else:
                    trans_len = None
                instance_results[instance][solver] = {
                    'cpu_time': float(row['cpu_time_s']),
                    'transition_length': trans_len,
                    'status': 'solved',
                }
            elif status == 'TIMEOUT':
                instance_results[instance][solver] = {'status': 'timeout'}
            else:
                instance_results[instance][solver] = {'status': 'na'}

    return instance_results

def compute_ablation_stats(instance_results):
    """Compute isShortest and comparison stats."""
    stats = {v: {'is_shortest': 0, 'solved': 0, 'timeout': 0, 'na': 0, 'times': []} for v in VARIANTS}

    # Instances where v47 wins but variant loses
    v47_only_wins = []
    variant_only_wins = []

    for instance, solver_results in instance_results.items():
        # Count basic stats
        for variant in VARIANTS:
            if variant in solver_results:
                s = solver_results[variant]['status']
                if s == 'solved':
                    stats[variant]['solved'] += 1
                elif s == 'timeout':
                    stats[variant]['timeout'] += 1
                else:
                    stats[variant]['na'] += 1

        # Compute isShortest among these variants
        valid_lengths = []
        for variant in VARIANTS:
            if variant in solver_results and solver_results[variant]['status'] == 'solved':
                tl = solver_results[variant].get('transition_length')
                if tl is not None:
                    valid_lengths.append((variant, tl))

        if not valid_lengths:
            continue

        min_length = min(tl for _, tl in valid_lengths)

        winners = []
        for variant, tl in valid_lengths:
            if tl == min_length:
                stats[variant]['is_shortest'] += 1
                stats[variant]['times'].append(solver_results[variant]['cpu_time'])
                winners.append(variant)

        # Track exclusive wins
        if 'v47' in winners and 'v47-a-b-clique' not in winners:
            v47_only_wins.append(instance)
        elif 'v47-a-b-clique' in winners and 'v47' not in winners:
            variant_only_wins.append(instance)

    return stats, v47_only_wins, variant_only_wins

def generate_latex_table(stats, v47_only, variant_only, output_path):
    import statistics

    lines = []
    lines.append(r'\begin{table}[t]')
    lines.append(r'\centering')
    lines.append(r'\caption{Ablation study: v47 (full) vs v47-a-b-clique (isShortest).}')
    lines.append(r'\label{tab:ablation}')
    lines.append(r'\begin{tabular}{l r r r}')
    lines.append(r'\toprule')
    lines.append(r'Variant & isShortest & Median time (s) & Solved \\')
    lines.append(r'\midrule')

    for variant in VARIANTS:
        s = stats[variant]
        median = statistics.median(s['times']) if s['times'] else 0
        label = VARIANT_LABELS[variant]
        lines.append(f"{label} & {s['is_shortest']} & {median:.2f} & {s['solved']} \\\\")

    lines.append(r'\midrule')
    lines.append(f"v47 only wins & \\multicolumn{{3}}{{l}}{{{len(v47_only)} instances}} \\\\")
    lines.append(f"v47-a-b-clique only wins & \\multicolumn{{3}}{{l}}{{{len(variant_only)} instances}} \\\\")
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
    output_tex = paper_dir / 'tables' / 'table7_ablation.tex'

    output_tex.parent.mkdir(parents=True, exist_ok=True)

    print("Loading official benchmark instances...")
    official_instances = load_official_instances(official_csv)
    print(f"  Found {len(official_instances)} instances")

    print("Loading results...")
    instance_results = load_results(results_csv, official_instances)

    print("Computing ablation stats...")
    stats, v47_only, variant_only = compute_ablation_stats(instance_results)

    for variant in VARIANTS:
        s = stats[variant]
        print(f"  {variant}: isShortest={s['is_shortest']}, solved={s['solved']}")

    print(f"\n  v47 only wins: {len(v47_only)}")
    print(f"  v47-a-b-clique only wins: {len(variant_only)}")

    print("\nGenerating LaTeX table...")
    generate_latex_table(stats, v47_only, variant_only, str(output_tex))

if __name__ == '__main__':
    main()
