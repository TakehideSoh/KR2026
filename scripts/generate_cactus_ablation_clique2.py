#!/usr/bin/env python3
"""
Generate cactus plot for ablation study on clique2 instances (40 instances).
Compares 4 SRIP variants (Hl always disabled) + SOTA solvers.
"""

import csv
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from collections import defaultdict
from pathlib import Path

TIMEOUT = 1800

# 4 ablation variants (Hl disabled) + 2 SOTA solvers
VARIANTS = {
    'v47-d1-d2':              {'label': 'SRIP (all)',       'color': '#1f77b4', 'marker': 'o'},
    'v47-a-b-d1-d2':          {'label': r'SRIP (+CC)',      'color': '#17becf', 'marker': 'P'},
    'v47-d1-d2-clique':       {'label': r'SRIP (+$H_d$)',   'color': '#8c564b', 'marker': 'X'},
    'v47-a-b-clique-d1-d2':   {'label': 'SRIP (none)',      'color': '#9467bd', 'marker': 'v'},
    'nuasp':                  {'label': 'NUASP',            'color': '#ff7f0e', 'marker': 's'},
    'reconfaigeration':       {'label': 'Reconf.',          'color': '#d62728', 'marker': 'D'},
}

# Clique2 instances: clique005_01 .. clique200_01
CLIQUE2_DATS = {f"clique{n:03d}_01.dat" for n in range(5, 201, 5)}


def load_results(filepath):
    """Load results for clique2 instances."""
    instance_results = defaultdict(dict)

    with open(filepath, 'r') as f:
        reader = csv.DictReader(f)
        for row in reader:
            solver = row['solver']
            if solver not in VARIANTS:
                continue

            dat_file = row['dat_file']
            if dat_file not in CLIQUE2_DATS:
                continue

            result = row['result']
            if result in ('YES', 'NO'):
                trans_len = row['transition_length']
                if trans_len and trans_len.strip():
                    trans_len = int(trans_len)
                else:
                    trans_len = None
                instance_results[dat_file][solver] = {
                    'cpu_time': float(row['cpu_time_s']),
                    'transition_length': trans_len,
                }

    return instance_results


def compute_is_shortest(instance_results):
    """Compute isShortest for each variant."""
    shortest_times = {v: [] for v in VARIANTS}

    for instance, solver_results in instance_results.items():
        valid_lengths = []
        for solver, data in solver_results.items():
            if data['transition_length'] is not None:
                valid_lengths.append(data['transition_length'])

        if not valid_lengths:
            continue

        min_length = min(valid_lengths)

        for solver, data in solver_results.items():
            if data['transition_length'] == min_length:
                shortest_times[solver].append(data['cpu_time'])

    return shortest_times


def generate_cactus_plot(shortest_times, output_path):
    """Generate cactus plot."""
    fig, ax = plt.subplots(figsize=(8, 6))

    for solver in VARIANTS:
        config = VARIANTS[solver]
        sorted_times = sorted(shortest_times[solver])
        n_shortest = len(sorted_times)

        if n_shortest == 0:
            continue

        x = np.arange(1, n_shortest + 1)

        ax.plot(x, sorted_times,
                label=f"{config['label']} ({n_shortest})",
                color=config['color'],
                marker=config['marker'],
                markersize=4,
                linewidth=1.5,
                alpha=0.8)

    ax.set_xlabel('Number of instances with shortest path', fontsize=16)
    ax.set_ylabel('CPU time (seconds)', fontsize=16)
    ax.tick_params(axis='both', labelsize=14)
    ax.set_xlim(0, 45)
    ax.set_ylim(0, TIMEOUT)
    ax.axhline(y=TIMEOUT, color='gray', linestyle='--', alpha=0.5)

    # Reorder legend: most solved at bottom (ascending sort)
    handles, labels = ax.get_legend_handles_labels()
    sorted_pairs = sorted(zip(handles, labels), key=lambda x: int(x[1].split('(')[-1].rstrip(')')))
    handles, labels = zip(*sorted_pairs)
    ax.legend(handles, labels, loc='upper right', fontsize=15)
    ax.grid(True, alpha=0.3)

    plt.tight_layout()
    plt.savefig(output_path, dpi=300, bbox_inches='tight')
    plt.savefig(output_path.replace('.pdf', '.png'), dpi=300, bbox_inches='tight')
    print(f"Saved: {output_path}")


def main():
    script_dir = Path(__file__).parent
    paper_dir = script_dir.parent

    results_csv = paper_dir / 'data' / 'all_results.csv'
    output_pdf = paper_dir / 'figures' / 'cactus_ablation_clique2.pdf'

    output_pdf.parent.mkdir(parents=True, exist_ok=True)

    print("Loading results for clique2 instances...")
    instance_results = load_results(results_csv)
    print(f"  Loaded {len(instance_results)} instances")

    print("Computing isShortest metric...")
    shortest_times = compute_is_shortest(instance_results)
    for solver in VARIANTS:
        print(f"  {VARIANTS[solver]['label']}: {len(shortest_times[solver])} isShortest")

    print("\nGenerating cactus plot...")
    generate_cactus_plot(shortest_times, str(output_pdf))


if __name__ == '__main__':
    main()
