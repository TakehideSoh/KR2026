#!/usr/bin/env python3
"""
Generate cactus plot (Figure 4) for the ISR solver comparison.
Evaluates based on isShortest: whether the solver achieved the shortest transition length
for each instance (ties count for all solvers that achieved the minimum).
"""

import csv
import matplotlib.pyplot as plt
import numpy as np
from collections import defaultdict
from pathlib import Path

# Configuration
TIMEOUT = 1800  # seconds
SOLVERS = {
    'v47-d1-d2': {'label': 'SRIP (all)', 'color': '#1f77b4', 'marker': 'o'},
    'v47-a-b-d1-d2': {'label': r'SRIP (+CC)', 'color': '#17becf', 'marker': 'P'},
    'v47-d1-d2-clique': {'label': r'SRIP (+$H_d$)', 'color': '#8c564b', 'marker': 'X'},
    'v47-a-b-clique-d1-d2': {'label': 'SRIP (none)', 'color': '#9467bd', 'marker': 'v'},
    'nuasp': {'label': 'NUASP', 'color': '#ff7f0e', 'marker': 's'},
    'paris': {'label': 'PARIS', 'color': '#2ca02c', 'marker': '^'},
    'reconfaigeration': {'label': 'Reconf.', 'color': '#d62728', 'marker': 'D'},
}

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

def load_results(filepath, official_instances):
    """Load results from CSV for all solvers, filtered to official instances."""
    # Store (cpu_time, transition_length) for each (instance, solver)
    results = defaultdict(dict)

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
                cpu_time = float(row['cpu_time_s'])
                trans_len = row['transition_length']
                # Parse transition length (may be empty for NO results)
                if trans_len and trans_len.strip():
                    trans_len = int(trans_len)
                else:
                    trans_len = None
                results[instance][solver] = {
                    'cpu_time': cpu_time,
                    'transition_length': trans_len
                }

    return results

def compute_is_shortest(results, plot_solvers):
    """
    For each instance, determine which solvers achieved the shortest transition length.
    The minimum is computed over plot_solvers for this comparison.
    Returns dict: solver -> list of cpu_times for instances where isShortest=True
    """
    shortest_times = {s: [] for s in plot_solvers}

    for instance, solver_results in results.items():
        # Find minimum transition length among plot_solvers for this comparison
        valid_lengths = []
        for solver in plot_solvers:
            if solver in solver_results and solver_results[solver]['transition_length'] is not None:
                data = solver_results[solver]
                valid_lengths.append(data['transition_length'])

        if not valid_lengths:
            continue

        min_length = min(valid_lengths)

        # Record only plot_solvers that achieved minimum length
        for solver, data in solver_results.items():
            if solver in plot_solvers and data['transition_length'] == min_length:
                shortest_times[solver].append(data['cpu_time'])

    return shortest_times

def generate_cactus_plot(shortest_times, output_path):
    """Generate and save cactus plot based on isShortest metric."""
    fig, ax = plt.subplots(figsize=(8, 6))

    for solver, config in SOLVERS.items():
        sorted_times = sorted(shortest_times[solver])
        n_shortest = len(sorted_times)
        x = np.arange(1, n_shortest + 1)

        ax.plot(x, sorted_times,
                label=f"{config['label']} ({n_shortest})",
                color=config['color'],
                marker=config['marker'],
                markersize=3,
                linewidth=1,
                alpha=0.8)

    ax.set_xlabel('Number of instances with shortest path (#best)', fontsize=16)
    ax.set_ylabel('CPU time (seconds)', fontsize=16)
    ax.tick_params(axis='both', labelsize=14)
    ax.set_xlim(0, 550)
    ax.set_ylim(0, TIMEOUT)
    ax.axhline(y=TIMEOUT, color='gray', linestyle='--', alpha=0.5)

    # Reorder legend: most solved at bottom
    handles, labels = ax.get_legend_handles_labels()
    # Sort by number of instances (extract from label), ascending so most is at bottom
    sorted_pairs = sorted(zip(handles, labels), key=lambda x: int(x[1].split('(')[-1].rstrip(')')))
    handles, labels = zip(*sorted_pairs)
    ax.legend(handles, labels, loc='upper left', fontsize=15)
    ax.grid(True, alpha=0.3)

    plt.tight_layout()
    plt.savefig(output_path, dpi=300, bbox_inches='tight')
    plt.savefig(output_path.replace('.pdf', '.png'), dpi=300, bbox_inches='tight')
    print(f"Saved: {output_path}")
    print(f"Saved: {output_path.replace('.pdf', '.png')}")

def main():
    script_dir = Path(__file__).parent
    paper_dir = script_dir.parent

    official_csv = paper_dir / 'data' / 'official_693.csv'
    results_csv = paper_dir / 'data' / 'all_results.csv'
    output_pdf = paper_dir / 'figures' / 'cactus_plot.pdf'

    # Ensure output directory exists
    output_pdf.parent.mkdir(parents=True, exist_ok=True)

    print("Loading official benchmark instances...")
    official_instances = load_official_instances(official_csv)
    print(f"  Found {len(official_instances)} instances")

    print("Loading results...")
    results = load_results(results_csv, official_instances)
    print(f"  Loaded results for {len(results)} instances")

    print("Computing isShortest metric...")
    shortest_times = compute_is_shortest(results, SOLVERS.keys())
    for solver in SOLVERS:
        print(f"  {solver}: {len(shortest_times[solver])} instances with shortest path")

    print("Generating cactus plot...")
    generate_cactus_plot(shortest_times, str(output_pdf))

if __name__ == '__main__':
    main()
