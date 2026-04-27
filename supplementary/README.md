# Supplementary Resources for Additional Clique-Partition Experiments

This directory collects the extra resources that were used for the
exact-vs-balanced clique-partition comparison during paper preparation.

## Included resources

- `scripts/solve_min_clique_partition.py`: exact minimum clique partition via OR-Tools CP-SAT
- `scripts/run_balanced_clique_cover.py`: wrapper for the balanced clique-cover analyzer
- `scripts/compare_exact_vs_balanced.py`: batch driver for the exact-vs-balanced comparison
- `balanced_rebuild/`: minimal Rust source for rebuilding the balanced analyzer
- `target/debug/analyze_graph_cliques`: prebuilt Linux x86_64 balanced analyzer
- `requirements.txt`: Python dependency file for the exact solver

## Included outputs

- `exact_vs_balanced_outputs/exact_vs_balanced_smoke/`: smoke-test outputs
- `exact_vs_balanced_outputs/exact_vs_balanced_n50/`: completed run for instances with `|V| <= 50`
- `exact_vs_balanced_outputs/exact_vs_balanced_n100/`: partial run for instances with `|V| <= 100`

## Benchmark layout

The added scripts are configured for the benchmark tree already bundled in this
artifact:

`benchmark/instances/2022benchmark/benchmark`

## Quick start

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt

python3 scripts/solve_min_clique_partition.py handcrafted/hc-square-01.col --print-cliques
python3 scripts/run_balanced_clique_cover.py --csv benchmark/instances/2022benchmark/benchmark/handcrafted/hc-square-01.col
python3 scripts/compare_exact_vs_balanced.py --max-vertices 50
```

The comparison driver requires `runsolver` and writes fresh rerun outputs to
`supplementary/exact_vs_balanced_outputs/exact_vs_balanced_n100_rerun/` by
default.
