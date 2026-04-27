# SRIP: SAT-based Reconfiguration of Independent set Problem Solver

## Artifact for KR 2026 (KR in the Wild track)

This artifact package supports reproducibility of the experimental results
presented in the paper. It contains the source code of SRIP, Dockerfiles for
building all solvers used in the evaluation, full solver logs, and scripts for
parsing logs and generating the tables and figures in the paper.

---

## Contents

```
artifact/
├── README.md                 # This file
├── requirements.txt          # Python dependency for the exact clique-partition script
├── balanced_rebuild/         # Minimal Rust source to rebuild the balanced analyzer
├── supplementary/            # Additional experiment resources and sample outputs
│   ├── README.md             # Quick-start guide for the supplementary bundle
│   └── exact_vs_balanced_outputs/
│       ├── exact_vs_balanced_smoke/  # Smoke-test outputs
│       ├── exact_vs_balanced_n50/    # Completed run for |V| <= 50
│       └── exact_vs_balanced_n100/   # Partial run for |V| <= 100
├── srip/                     # SRIP solver source code
│   ├── src/                  # Rust source files
│   │   ├── main.rs           # CLI entry point
│   │   ├── lib.rs            # Library exports
│   │   ├── graph.rs          # Graph data structures
│   │   ├── isrp.rs           # ISRP problem representation
│   │   ├── full_solver_v3.rs # Main BMC solver (CaDiCaL 3.0.0)
│   │   └── full_solver_v4.rs # Variant with hard clauses at lower bound
│   ├── Cargo.toml            # Rust package manifest
│   ├── Cargo.lock            # Dependency lock file
│   ├── Dockerfile            # Docker build for SRIP (dist version)
│   └── Dockerfile.full       # Docker build for SRIP (full version with benchmark support)
├── target/
│   └── debug/
│       └── analyze_graph_cliques  # Prebuilt Linux x86_64 balanced analyzer
├── sota-solvers/             # State-of-the-art solver infrastructure
│   ├── Dockerfile            # Multi-stage Docker build for NUASP, PARIS, Reconf.
│   ├── run_benchmark.sh      # Run a single benchmark instance
│   └── run_all.sh            # Batch runner for all instances
├── logs/                     # Solver execution logs (split into <100 MB parts)
│   ├── solver_logs.tar.gz.partaa
│   ├── solver_logs.tar.gz.partab
│   ├── solver_logs.tar.gz.partac
│   ├── solver_logs.tar.gz.partad
│   └── solver_logs.tar.gz.partae
├── benchmark/                # Benchmark instance lists, instances, and parsed results
│   ├── official_693.csv      # 693 CoRe Challenge 2022/2023 instance list
│   ├── clique2.csv           # 40 handcrafted clique-cycle instance list
│   ├── all_results.csv       # Parsed results for all solvers and configurations
│   └── instances/            # Benchmark instance files (.col/.dat)
│       ├── 2022benchmark/    # CoRe Challenge 2022/2023 instances
│       │   └── benchmark/
│       │       ├── color04/  # Graph coloring instances
│       │       ├── grid/     # Grid graph instances
│       │       ├── queen/    # Queen graph instances
│       │       ├── handcrafted/ # Long-step instances
│       │       ├── power/    # Power graph instances
│       │       ├── sp/       # Shortest path instances
│       │       └── square/   # Square graph instances
│       ├── exp_instance/     # Exponentially hard instances
│       ├── hand_made_wide/   # Handcrafted wide instances
│       ├── ph-isr/           # Pigeonhole-based ISR instances
│       ├── random_instance/  # Random graph instances
│       └── clique2/          # Clique-cycle instance generator
│           ├── generate_clique2.py  # Python generator
│           └── generate.sh          # Wrapper: generates the 40 paper instances
└── scripts/                  # Log parsing and figure/table generation scripts
    ├── parse_v47.py          # Parser for SRIP (v47) solver logs
    ├── parse_nuasp.py        # Parser for NUASP solver logs
    ├── parse_paris.py        # Parser for PARIS solver logs
    ├── parse_reconfaigeration.py  # Parser for Reconf. solver logs
    ├── find_all_instances.sh      # Find all benchmark .col/.dat pairs
    ├── make_instance_list.sh      # Generate instance list CSV
    ├── generate_all_results.py    # Aggregate parsed results into all_results.csv
    ├── generate_cactus_plot.py    # Generate Figure 4 (cactus plot)
    ├── generate_cactus_ablation_clique2.py  # Generate ablation cactus plot
    ├── generate_table1.py         # Generate Table 1
    ├── generate_table2_unique.py  # Generate Table 2
    ├── generate_table3_vertices.py # Generate Table 3
    ├── generate_table4_length.py  # Generate Table 4
    ├── generate_table5_vxl.py     # Generate Table 5
    ├── generate_table6_category.py # Generate Table 6
    ├── generate_table7_ablation.py # Generate Table 7
    ├── solve_min_clique_partition.py  # Exact minimum clique partition via OR-Tools CP-SAT
    ├── run_balanced_clique_cover.py   # Wrapper for the balanced clique-cover analyzer
    └── compare_exact_vs_balanced.py   # Batch comparison: exact vs. balanced
```

---

## 1. Building SRIP

SRIP is written in Rust and uses CaDiCaL 3.0.0 as the SAT solver backend.
The easiest way to build is via Docker.

### Docker build

```bash
# From the parent directory containing clique4rust/ and cadical-sys-v3/ dependencies
docker build -f srip/Dockerfile -t srip .
```

The Dockerfile performs a multi-stage build:
1. Compiles [runsolver](https://github.com/utpalbora/runsolver) for resource monitoring
2. Compiles [Cardinality-CDCL](https://github.com/jreeves3/Cardinality-CDCL) (optional baseline)
3. Builds SRIP with CaDiCaL 3.0.0 (BVE enabled)

### Running SRIP

```bash
# Basic usage
srip <graph.col> <instance.dat>

# With options
srip [options] <graph.col> <instance.dat>

# Options:
#   -s, --solver <v3|v4>       Solver variant (default: v3)
#   -op, --ablation <spec>     Ablation configuration (default: f = full)
#   -m, --max-steps <n>        Maximum BMC steps (default: unlimited)
#   -v, --verbose              Verbose output
```

### Ablation configurations

The `-op` option controls which techniques are enabled.
The format is `f` (full) or `b` (basic), followed by `-` to disable features.

SRIP implements the following techniques on top of a basic BMC framework:
- **CC** (Clique-partition-based Cardinality encoding): reduces the exact-k
  cardinality constraint from O(lnk) to O(lmk) clauses by partitioning
  vertices into cliques. Controlled by the `clique` feature flag.
- **H_d** (Pruning constraints): token fixation and monotonicity constraints
  that prune the search space. Controlled by the `a` and `b` feature flags.

The internal feature flags `d1` and `d2` correspond to additional pruning
constraints (H_l) that are not used in the paper's final configuration.
The paper evaluates **4 ablation variants**, all with H_l disabled (`-d1-d2`):

| `-op` value | Paper label | Techniques enabled |
|-------------|-------------|-------------------|
| `f-d1-d2` | **SRIP (all)** | CC + H_d |
| `f-a-b-d1-d2` | SRIP (+CC) | CC only |
| `f-d1-d2-clique` | SRIP (+H_d) | H_d only |
| `f-a-b-clique-d1-d2` | SRIP (none) | Basic BMC (no enhancements) |

Note: The default configuration `f` enables all features including H_l.
The paper's "SRIP (all)" corresponds to `f-d1-d2`, not `f`.

### Via Docker with runsolver

```bash
# Run SRIP (all) = CC + H_d
docker run -v /path/to/benchmark:/data srip \
    -C 1800 -W 1800 -R 8192 \
    -w /data/watch.log -v /data/values.log -o /data/output.log \
    srip -op f-d1-d2 /data/graph.col /data/instance.dat
```

---

## 2. Building SOTA Solvers

The `sota-solvers/Dockerfile` builds a container with three state-of-the-art
ISR solvers from the CoRe Challenge 2023:

- **NUASP** - ASP-based solver using clingo
- **PARIS** - Planning-based solver using Scorpion and SymK (Fast Downward variants)
- **Reconfaigeration** - Model-checking-based solver using AIG/ABC

### Docker build

```bash
docker build -f sota-solvers/Dockerfile -t sota-benchmark .
```

Note: The PARIS solver requires CPLEX (IBM). Place the CPLEX installation in
`benchmark/cplex/` before building.

### Running a benchmark

```bash
# Single instance
docker run -v /path/to/instances:/data -v /path/to/results:/results \
    sota-benchmark /solvers/run_benchmark.sh <solver> shortest /data/graph.col /data/instance.dat

# All instances in a directory
docker run -v /path/to/instances:/data -v /path/to/results:/results \
    sota-benchmark /solvers/run_all.sh <solver> shortest /data

# Solvers: nu-asp, paris, reconf
# Tracks: existent, shortest, longest
```

---

## 3. Benchmark Instances

### CoRe Challenge instances (693)

The benchmark set consists of 693 instances from the
[CoRe Challenge 2022/2023](https://core-challenge.github.io/2023/),
organized into 7 categories:

| Category | #Instances | Description |
|----------|-----------|-------------|
| color04 | 202 | Graph coloring instances |
| grid | 49 | Grid graph instances |
| queen | 48 | Queen graph instances |
| long-step | 138 | Instances requiring long reconfiguration sequences |
| random | 200 | Random graph instances |
| exp | 20 | Exponentially hard instances |
| ph-isr | 36 | Pigeonhole-based ISR instances |

The instance list is in `benchmark/official_693.csv` (format: `col_path,dat_path`).
The instance files are in `benchmark/instances/`.

### Clique-cycle instances (40)

40 handcrafted instances based on clique-cycle graphs (n = 5, 10, ..., 200),
designed to demonstrate the effectiveness of the clique-partition-based
cardinality encoding. Each instance consists of n cliques of size n, with
external edges forming a cycle over high-degree vertices.

The instance list is in `benchmark/clique2.csv`. Instead of the generated
files (which can be very large for large n), we provide the generator script.
To generate the 40 instances used in the paper:

```bash
cd benchmark/instances/clique2/
./generate.sh
```

This runs the Python generator and keeps only the 40 instances used in the
paper (n = 5, 10, ..., 200), producing `cliqueNNN.col` (graph) and
`cliqueNNN_01.dat` (start/goal) for each n.

---

## 4. Solver Logs

The solver logs (~384 MB total) are split into parts under 100 MB each
for compatibility with GitHub file size limits.

### Reassembling and extracting

```bash
cd logs/
cat solver_logs.tar.gz.part* > solver_logs.tar.gz
tar xzf solver_logs.tar.gz
```

### Directory structure

After extraction, logs are organized into two benchmark suites, each
containing logs for all 7 solvers (3 SOTA + 4 SRIP variants):

```
core-challenge-693/              # CoRe Challenge benchmark (693 instances)
├── logs-nuasp/                  # NUASP
├── logs-paris/                  # PARIS
├── logs-reconfaigeration/       # Reconfaigeration
├── logs-v47-full-op-f-d1-d2/              # SRIP (all)  = CC + H_d
├── logs-v47-full-op-f-a-b-d1-d2/          # SRIP (+CC)  = CC only
├── logs-v47-full-op-f-d1-d2-clique/       # SRIP (+H_d) = H_d only
└── logs-v47-full-op-f-a-b-clique-d1-d2/   # SRIP (none) = basic BMC

clique2/                         # Clique-cycle benchmark (40 instances)
├── logs-nuasp/
├── logs-paris/
├── logs-reconfaigeration/
├── logs-v47-full-op-f-d1-d2/
├── logs-v47-full-op-f-a-b-d1-d2/
├── logs-v47-full-op-f-d1-d2-clique/
└── logs-v47-full-op-f-a-b-clique-d1-d2/
```

### SRIP ablation variant mapping

The directory names encode disabled features with `-` prefixes.
All 4 variants disable H_l (`-d1-d2`); they differ in CC (`clique`) and H_d (`a`, `b`):

| Directory name | Paper label | CC | H_d | Description |
|---------------|-------------|:--:|:---:|-------------|
| `logs-v47-full-op-f-d1-d2` | **SRIP (all)** | Yes | Yes | Full system (as presented in the paper) |
| `logs-v47-full-op-f-a-b-d1-d2` | SRIP (+CC) | Yes | No | Clique encoding only |
| `logs-v47-full-op-f-d1-d2-clique` | SRIP (+H_d) | No | Yes | Pruning constraints only |
| `logs-v47-full-op-f-a-b-clique-d1-d2` | SRIP (none) | No | No | Basic BMC baseline |

### Log files per instance

Each instance directory (e.g., `logs-nuasp/1-FullIns_3_01/`) contains 3 files:

- **`output.log`**: Solver output (solution, transition length, answer)
- **`values.log`**: Resource usage from runsolver (CPU time, memory, timeout status)
- **`watch.log`**: Detailed execution trace (system info, timing checkpoints)

Example `output.log` (SRIP):
```
c 0.0020: solving shortest clique005_01
c 0.0040: Wrote /tmp/clique005_01.aag
c 0.0790: Wrote /tmp/clique005_01.aig
c 0.1090: Found solution, Length: 6
s 1 7 11 17 22
t 3 6 13 16 23
a YES
```

Example `values.log`:
```
WCTIME=0.294638
CPUTIME=0.058965
USERTIME=0.022838
SYSTEMTIME=0.036127
MAXVM=12584
TIMEOUT=false
MEMOUT=false
EXITSTATUS=0
```

---

## 5. Parsing Logs and Generating Results

### Step 1: Parse solver logs

Each solver has a dedicated parser script in `scripts/`:

```bash
# Parse SRIP logs (SRIP (all) on CoRe Challenge)
python3 scripts/parse_v47.py logs/core-challenge-693/logs-v47-full-op-f-d1-d2/ > results_srip.csv

# Parse NUASP logs
python3 scripts/parse_nuasp.py logs/core-challenge-693/logs-nuasp/ > results_nuasp.csv

# Parse PARIS logs
python3 scripts/parse_paris.py logs/core-challenge-693/logs-paris/ > results_paris.csv

# Parse Reconfaigeration logs
python3 scripts/parse_reconfaigeration.py logs/core-challenge-693/logs-reconfaigeration/ > results_reconf.csv
```

### Step 2: Aggregate results

```bash
python3 scripts/generate_all_results.py
```

This produces `all_results.csv` with columns:
```
col_file, dat_file, vertices, edges, tokens, solver, status, result,
cpu_time_s, memory_kb, transition_length, vars, clauses
```

### Step 3: Generate tables and figures

```bash
# Tables
python3 scripts/generate_table1.py        # Table 1: Overall comparison
python3 scripts/generate_table3_vertices.py # Table 3: Breakdown by |V|xL
python3 scripts/generate_table4_length.py  # Table 4: Breakdown by transition length
python3 scripts/generate_table5_vxl.py     # Table 5: Breakdown by |V|xL
python3 scripts/generate_table6_category.py # Table 6: Breakdown by category
python3 scripts/generate_table7_ablation.py # Table 7: Ablation study

# Figures
python3 scripts/generate_cactus_plot.py    # Figure 4: Cactus plot
```

---

## 6. Supplementary Resources for the Additional Clique-Partition Experiment

The artifact also includes the resources used for the supplementary
exact-vs-balanced clique-partition comparison during paper preparation. These
resources reuse the benchmark instances already bundled under
`benchmark/instances/2022benchmark/benchmark`.

- `scripts/solve_min_clique_partition.py`: exact minimum clique partition via OR-Tools CP-SAT
- `scripts/run_balanced_clique_cover.py`: wrapper for the balanced clique-cover analyzer
- `scripts/compare_exact_vs_balanced.py`: sequential comparison driver under `runsolver`
- `balanced_rebuild/`: minimal Rust source for rebuilding the balanced analyzer
- `target/debug/analyze_graph_cliques`: prebuilt Linux x86_64 analyzer binary
- `supplementary/exact_vs_balanced_outputs/`: included smoke outputs, completed `|V| <= 50` results, and a partial `|V| <= 100` run
- `supplementary/README.md`: quick-start notes for this supplementary bundle

To install the Python dependency for the exact solver:

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
```

The batch comparison driver requires `runsolver` and writes fresh rerun outputs
to `supplementary/exact_vs_balanced_outputs/exact_vs_balanced_n100_rerun/` by
default.

---

## 7. Key Results Summary

On the CoRe Challenge benchmark (693 instances, 1800s timeout):

| Solver | #Best (shortest path) |
|--------|-----------------------|
| SRIP (all) | **477** |
| SRIP (+CC) | 458 |
| NUASP | 432 |
| SRIP (+H_d) | 415 |
| PARIS | 316 |
| Reconf. | 300 |
| SRIP (none) | 250 |

SRIP achieves the best results on 477 out of 693 instances, surpassing the
previous best solver NUASP by 45 instances. The clique-partition-based
cardinality encoding (CC) is the dominant factor, while the pruning
constraints (H_d) provide complementary gains.

---

## 8. System Requirements

- **Docker** (for building solvers)
- **Rust 1.83+** (for building SRIP without Docker)
- **Python 3.8+** with `matplotlib`, `numpy`, `ortools` (for generating tables/figures and the supplementary exact solver)
- **runsolver** (for the supplementary exact-vs-balanced comparison driver)
- **Timeout**: Experiments use a 1800-second CPU time limit
- **Memory**: 8 GB per solver instance recommended

---

## License

See the paper for details on the SRIP solver and its techniques.
The benchmark instances are from the [CoRe Challenge](https://core-challenge.github.io/2023/).
