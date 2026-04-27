#!/usr/bin/env python3
"""
Generate Table 6: Breakdown by category (isShortest metric).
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

# Category mapping based on file path or filename patterns
CATEGORY_ORDER = [
    'color04',
    'grid',
    'queen',
    'handcrafted',
    'random',
    'exp',
    'ph-isr',
]

CATEGORY_DISPLAY = {
    'color04': 'color04',
    'grid': 'grid',
    'queen': 'queen',
    'handcrafted': 'long-step',
    'random': 'random',
    'exp': 'exp',
    'ph-isr': 'ph-isr',
}


def get_category(path_line):
    """Extract category from the official_693.csv path line."""
    parts = path_line.split('/')

    # Path structure: benchmark/2022benchmark/benchmark/CATEGORY/...
    if len(parts) >= 4:
        cat = parts[3]

        # Map folder names to unified categories
        # Only instances under color04/ folder are color04
        if cat == 'color04':
            return 'color04'
        elif cat == 'grid':
            return 'grid'
        elif cat == 'queen':
            return 'queen'
        elif cat in ('handcrafted', 'power', 'square', 'sp', 'hand_made_wide'):
            return 'handcrafted'
        elif cat == 'random_instance':
            return 'random'
        elif cat == 'exp_instance':
            return 'exp'
        elif cat == 'ph-isr':
            return 'ph-isr'

    # Handle special cases where filename contains category info (no folder path)
    col_file = path_line.split(',')[0].split('/')[-1]

    if col_file.startswith('suzuki_instance'):
        return 'handcrafted'
    elif 'exp_instance' in col_file:
        return 'exp'
    elif col_file.startswith('ph-'):
        return 'ph-isr'
    elif col_file.startswith('random_instance'):
        return 'random'
    elif col_file.startswith('hc-'):
        return 'handcrafted'
    elif col_file.startswith('sp'):
        return 'handcrafted'
    elif col_file.startswith('queen'):
        return 'queen'
    elif col_file.startswith('grid'):
        return 'grid'

    return 'other'  # Unknown category


def load_official_instances_with_category(filepath):
    """Load official instances with their categories."""
    instances = {}
    with open(filepath, 'r') as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            parts = line.split(',')
            if len(parts) >= 2:
                col_file = parts[0].split('/')[-1]
                dat_file = parts[1].split('/')[-1]
                category = get_category(line)
                instances[(col_file, dat_file)] = category
    return instances


def load_results(filepath, official_instances):
    """Load results for official instances."""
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

                instance_results[instance][solver] = {
                    'transition_length': trans_len,
                }

    return instance_results


def compute_stats_by_category(instance_results, official_instances):
    """Compute isShortest counts by category."""
    # Initialize counts
    cat_counts = {cat: {s: 0 for s in SOLVERS} for cat in CATEGORY_ORDER}
    cat_totals = {cat: 0 for cat in CATEGORY_ORDER}

    for instance, category in official_instances.items():
        if category not in cat_totals:
            continue
        cat_totals[category] += 1

        if instance not in instance_results:
            continue

        solver_results = instance_results[instance]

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
                    cat_counts[category][solver] += 1

    return cat_counts, cat_totals


def generate_latex_table(cat_counts, cat_totals, output_path):
    lines = []
    lines.append(r'\begin{table}[t]')
    lines.append(r'\centering')
    lines.append(r'\caption{Breakdown by benchmark category (\#best).}')
    lines.append(r'\label{tab:category}')
    lines.append(r'\begin{tabular}{l r r r r r}')
    lines.append(r'\toprule')

    header = r'Category & \#Inst'
    for solver in SOLVERS:
        header += f' & {SOLVER_LABELS[solver]}'
    header += r' \\'
    lines.append(header)
    lines.append(r'\midrule')

    grand_totals = {s: 0 for s in SOLVERS}
    grand_inst = 0

    for cat in CATEGORY_ORDER:
        total = cat_totals[cat]
        if total == 0:
            continue
        display_name = CATEGORY_DISPLAY[cat]
        row = f'{display_name} & {total}'
        # Find max value for this row
        counts = [cat_counts[cat][solver] for solver in SOLVERS]
        max_cnt = max(counts)
        for solver in SOLVERS:
            cnt = cat_counts[cat][solver]
            if cnt == max_cnt:
                row += f' & \\textbf{{{cnt}}}'
            else:
                row += f' & {cnt}'
            grand_totals[solver] += cnt
        grand_inst += total
        row += r' \\'
        lines.append(row)

    # Add total row
    lines.append(r'\midrule')
    row = f'Total & {grand_inst}'
    # Find max value for total row
    total_counts = [grand_totals[solver] for solver in SOLVERS]
    max_total = max(total_counts)
    for solver in SOLVERS:
        cnt = grand_totals[solver]
        if cnt == max_total:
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
    output_tex = paper_dir / 'tables' / 'table6_category.tex'

    output_tex.parent.mkdir(parents=True, exist_ok=True)

    print("Loading official benchmark instances with categories...")
    official_instances = load_official_instances_with_category(official_csv)
    print(f"  Found {len(official_instances)} instances")

    # Print category distribution
    cat_dist = defaultdict(int)
    for inst, cat in official_instances.items():
        cat_dist[cat] += 1
    print("  Category distribution:")
    for cat in CATEGORY_ORDER:
        print(f"    {cat}: {cat_dist[cat]}")

    print("\nLoading results...")
    instance_results = load_results(results_csv, official_instances)

    print("Computing stats by category...")
    cat_counts, cat_totals = compute_stats_by_category(instance_results, official_instances)

    print("\nGenerating LaTeX table...")
    generate_latex_table(cat_counts, cat_totals, str(output_tex))


if __name__ == '__main__':
    main()
