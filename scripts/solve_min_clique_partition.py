#!/usr/bin/env python3
"""Solve an exact minimum clique partition via complement coloring.

The input graph is read from a DIMACS-like ``.col`` file under the artifact's
benchmark tree.
For a graph G, a clique partition of G is equivalent to a proper coloring of the
complement graph G^c. This script formulates that coloring problem as a CP-SAT
model and minimizes the number of colors exactly.

Supported ``.col`` header styles:
  - ``p <num_vertices> <num_edges>``
  - ``p edge <num_vertices> <num_edges>``

Examples:
  python3 scripts/solve_min_clique_partition.py handcrafted/hc-square-01.col \
      --print-cliques
  python3 scripts/solve_min_clique_partition.py benchmark/instances/2022benchmark/benchmark/handcrafted/hc-square-01.col \
      --print-cliques
"""

from __future__ import annotations

import argparse
import sys
from dataclasses import dataclass
from pathlib import Path

from ortools.sat.python import cp_model


@dataclass
class Graph:
    path: Path
    num_vertices: int
    num_edges: int
    adjacency: list[set[int]]


@dataclass
class SolveResult:
    status_name: str
    color_assignment: list[int]
    clique_count: int
    optimality_proven: bool
    best_proved_lower_bound: int
    wall_time_sec: float
    conflicts: int
    branches: int
    non_edge_count: int


def parse_args() -> argparse.Namespace:
    repo_root = Path(__file__).resolve().parents[1]
    default_benchmark_root = repo_root / "benchmark/instances/2022benchmark/benchmark"

    parser = argparse.ArgumentParser(
        description=(
            "Solve the minimum clique partition exactly by coloring the "
            "complement graph with OR-Tools CP-SAT."
        )
    )
    parser.add_argument(
        "instance",
        help=(
            "Path to a .col file, a path relative to --benchmark-root, "
            "or a unique basename under --benchmark-root."
        ),
    )
    parser.add_argument(
        "--benchmark-root",
        type=Path,
        default=default_benchmark_root,
        help="Root directory used when resolving benchmark instances.",
    )
    parser.add_argument(
        "--time-limit",
        type=float,
        default=None,
        help="Optional time limit in seconds. If omitted, the solver runs until proof.",
    )
    parser.add_argument(
        "--workers",
        type=int,
        default=0,
        help="CP-SAT worker count. 0 lets OR-Tools choose automatically.",
    )
    parser.add_argument(
        "--print-cliques",
        action="store_true",
        help="Print the actual clique partition after solving.",
    )
    parser.add_argument(
        "--log-search",
        action="store_true",
        help="Enable OR-Tools search logging.",
    )
    return parser.parse_args()


def resolve_instance_path(instance_spec: str, benchmark_root: Path) -> Path:
    candidates: list[Path] = []
    raw_path = Path(instance_spec)
    names_to_try = [instance_spec]
    if not instance_spec.endswith(".col"):
        names_to_try.append(f"{instance_spec}.col")

    if raw_path.exists():
        return raw_path.resolve()

    for name in names_to_try:
        candidate = benchmark_root / name
        if candidate.exists():
            return candidate.resolve()

    for name in names_to_try:
        candidates.extend(sorted(benchmark_root.rglob(name)))

    unique_candidates = []
    seen = set()
    for candidate in candidates:
        resolved = candidate.resolve()
        if resolved not in seen:
            unique_candidates.append(resolved)
            seen.add(resolved)

    if not unique_candidates:
        raise FileNotFoundError(
            f"Could not resolve instance '{instance_spec}' under '{benchmark_root}'."
        )

    if len(unique_candidates) > 1:
        formatted = "\n".join(
            f"  - {path.relative_to(benchmark_root.resolve())}"
            for path in unique_candidates[:20]
        )
        raise ValueError(
            f"Instance '{instance_spec}' matched multiple files under "
            f"'{benchmark_root}'. Pass a more specific relative path.\n{formatted}"
        )

    return unique_candidates[0]


def parse_col_graph(path: Path) -> Graph:
    num_vertices: int | None = None
    declared_edges: int | None = None
    adjacency: list[set[int]] | None = None
    seen_edges: set[tuple[int, int]] = set()

    with path.open("r", encoding="utf-8") as handle:
        for line_number, raw_line in enumerate(handle, start=1):
            line = raw_line.strip()
            if not line or line.startswith("c"):
                continue

            parts = line.split()
            tag = parts[0]

            if tag == "p":
                if len(parts) == 3:
                    num_vertices = int(parts[1])
                    declared_edges = int(parts[2])
                elif len(parts) >= 4 and parts[1] == "edge":
                    num_vertices = int(parts[2])
                    declared_edges = int(parts[3])
                else:
                    raise ValueError(
                        f"Unsupported problem line at {path}:{line_number}: {line}"
                    )
                adjacency = [set() for _ in range(num_vertices)]
                continue

            if tag != "e":
                continue

            if adjacency is None or num_vertices is None:
                raise ValueError(f"Edge before problem line at {path}:{line_number}")

            if len(parts) < 3:
                raise ValueError(f"Invalid edge line at {path}:{line_number}: {line}")

            u = int(parts[1]) - 1
            v = int(parts[2]) - 1

            if not (0 <= u < num_vertices and 0 <= v < num_vertices):
                raise ValueError(f"Vertex out of range at {path}:{line_number}: {line}")

            if u == v:
                continue

            a, b = (u, v) if u < v else (v, u)
            if (a, b) in seen_edges:
                continue

            seen_edges.add((a, b))
            adjacency[a].add(b)
            adjacency[b].add(a)

    if adjacency is None or num_vertices is None:
        raise ValueError(f"No problem line found in '{path}'.")

    if declared_edges is not None and declared_edges != len(seen_edges):
        print(
            (
                f"warning: declared edge count {declared_edges} does not match "
                f"parsed edge count {len(seen_edges)} for '{path}'"
            ),
            file=sys.stderr,
        )

    return Graph(
        path=path,
        num_vertices=num_vertices,
        num_edges=len(seen_edges),
        adjacency=adjacency,
    )


def complement_degree_order(graph: Graph) -> list[int]:
    return sorted(
        range(graph.num_vertices),
        key=lambda v: (graph.num_vertices - 1 - len(graph.adjacency[v]), v),
        reverse=True,
    )


def greedy_clique_partition_upper_bound(
    graph: Graph, order: list[int]
) -> tuple[list[int], list[list[int]]]:
    """First-fit coloring on the complement, represented as cliques in G."""
    color_of = [-1] * graph.num_vertices
    cliques: list[list[int]] = []

    for vertex in order:
        placed = False
        for color, clique in enumerate(cliques):
            if all(other in graph.adjacency[vertex] for other in clique):
                clique.append(vertex)
                color_of[vertex] = color
                placed = True
                break

        if not placed:
            color_of[vertex] = len(cliques)
            cliques.append([vertex])

    return color_of, cliques


def normalize_colors(colors: list[int], order: list[int]) -> list[int]:
    mapping: dict[int, int] = {}
    next_color = 0
    normalized = [-1] * len(colors)

    for vertex in order:
        color = colors[vertex]
        if color not in mapping:
            mapping[color] = next_color
            next_color += 1
        normalized[vertex] = mapping[color]

    return normalized


def build_feasibility_model(
    graph: Graph,
    order: list[int],
    num_colors: int,
) -> tuple[cp_model.CpModel, list[cp_model.IntVar], int]:
    model = cp_model.CpModel()
    color_vars = [
        model.NewIntVar(0, num_colors - 1, f"color_{vertex + 1}")
        for vertex in range(graph.num_vertices)
    ]

    # Break color permutation symmetry.
    model.Add(color_vars[order[0]] == 0)
    for position, vertex in enumerate(order):
        model.Add(color_vars[vertex] <= min(position, num_colors - 1))

    non_edge_count = 0
    for u in range(graph.num_vertices):
        neighbors = graph.adjacency[u]
        for v in range(u + 1, graph.num_vertices):
            if v in neighbors:
                continue
            model.Add(color_vars[u] != color_vars[v])
            non_edge_count += 1

    ordered_vars = [color_vars[vertex] for vertex in order]
    model.AddDecisionStrategy(
        ordered_vars,
        cp_model.CHOOSE_FIRST,
        cp_model.SELECT_MIN_VALUE,
    )

    return model, color_vars, non_edge_count


def solve_with_fixed_color_count(
    graph: Graph,
    order: list[int],
    num_colors: int,
    time_limit: float | None,
    workers: int,
    log_search: bool,
    hint_colors: list[int] | None = None,
) -> tuple[int, cp_model.CpSolver, list[cp_model.IntVar], int]:
    model, color_vars, non_edge_count = build_feasibility_model(graph, order, num_colors)

    if hint_colors is not None:
        normalized_hint = normalize_colors(hint_colors, order)
        if max(normalized_hint) < num_colors:
            for vertex, color in enumerate(normalized_hint):
                model.AddHint(color_vars[vertex], color)

    solver = cp_model.CpSolver()
    if time_limit is not None:
        solver.parameters.max_time_in_seconds = time_limit
    if workers > 0:
        solver.parameters.num_search_workers = workers
    solver.parameters.log_search_progress = log_search
    solver.parameters.symmetry_level = 2

    status = solver.Solve(model)
    return status, solver, color_vars, non_edge_count


def solve_minimum_clique_partition(
    graph: Graph,
    time_limit: float | None,
    workers: int,
    log_search: bool,
) -> SolveResult:
    if graph.num_vertices == 0:
        raise ValueError("Empty graphs are not supported by this script.")

    order = complement_degree_order(graph)
    greedy_colors, greedy_cliques = greedy_clique_partition_upper_bound(graph, order)
    best_colors = normalize_colors(greedy_colors, order)
    best_clique_count = len(greedy_cliques)
    best_proved_lower_bound = 1
    total_conflicts = 0
    total_branches = 0
    total_wall_time = 0.0
    non_edge_count = graph.num_vertices * (graph.num_vertices - 1) // 2 - graph.num_edges

    if best_clique_count == 1:
        return SolveResult(
            status_name="OPTIMAL",
            color_assignment=best_colors,
            clique_count=1,
            optimality_proven=True,
            best_proved_lower_bound=1,
            wall_time_sec=0.0,
            conflicts=0,
            branches=0,
            non_edge_count=non_edge_count,
        )

    color_count = best_clique_count - 1
    while color_count >= 1:
        remaining_time = None
        if time_limit is not None:
            remaining_time = max(0.0, time_limit - total_wall_time)
            if remaining_time <= 0.0:
                break

        status, solver, color_vars, current_non_edge_count = solve_with_fixed_color_count(
            graph=graph,
            order=order,
            num_colors=color_count,
            time_limit=remaining_time,
            workers=workers,
            log_search=log_search,
            hint_colors=best_colors,
        )
        total_wall_time += solver.WallTime()
        total_conflicts += solver.NumConflicts()
        total_branches += solver.NumBranches()
        non_edge_count = current_non_edge_count

        if status in (cp_model.OPTIMAL, cp_model.FEASIBLE):
            best_colors = normalize_colors(
                [solver.Value(color_var) for color_var in color_vars],
                order,
            )
            best_clique_count = len(set(best_colors))
            color_count = best_clique_count - 1
            continue

        if status == cp_model.INFEASIBLE:
            best_proved_lower_bound = color_count + 1
            return SolveResult(
                status_name="OPTIMAL",
                color_assignment=best_colors,
                clique_count=best_clique_count,
                optimality_proven=True,
                best_proved_lower_bound=best_proved_lower_bound,
                wall_time_sec=total_wall_time,
                conflicts=total_conflicts,
                branches=total_branches,
                non_edge_count=non_edge_count,
            )

        break

    best_proved_lower_bound = min(best_proved_lower_bound, best_clique_count)
    return SolveResult(
        status_name="FEASIBLE",
        color_assignment=best_colors,
        clique_count=best_clique_count,
        optimality_proven=False,
        best_proved_lower_bound=best_proved_lower_bound,
        wall_time_sec=total_wall_time,
        conflicts=total_conflicts,
        branches=total_branches,
        non_edge_count=non_edge_count,
    )


def extract_cliques_from_colors(colors: list[int]) -> list[list[int]]:
    grouped: dict[int, list[int]] = {}
    for vertex, color in enumerate(colors, start=1):
        grouped.setdefault(color, []).append(vertex)

    cliques = [sorted(vertices) for _, vertices in sorted(grouped.items())]
    cliques.sort(key=lambda clique: (-len(clique), clique))
    return cliques


def validate_cliques(graph: Graph, cliques: list[list[int]]) -> None:
    covered = set()
    for clique in cliques:
        for vertex in clique:
            if vertex in covered:
                raise AssertionError(f"Vertex {vertex} appears in multiple cliques.")
            covered.add(vertex)

        zero_based = [vertex - 1 for vertex in clique]
        for i, u in enumerate(zero_based):
            for v in zero_based[i + 1 :]:
                if v not in graph.adjacency[u]:
                    raise AssertionError(
                        f"Vertices {u + 1} and {v + 1} are not adjacent in the original graph."
                    )

    expected = set(range(1, graph.num_vertices + 1))
    if covered != expected:
        missing = sorted(expected - covered)
        raise AssertionError(f"Partition does not cover all vertices. Missing: {missing}")


def print_solution(
    graph: Graph,
    result: SolveResult,
    print_cliques: bool,
) -> int:
    print(f"instance: {graph.path}")
    print(f"vertices: {graph.num_vertices}")
    print(f"edges: {graph.num_edges}")
    print(f"complement_edges: {result.non_edge_count}")
    print(f"solver_status: {result.status_name}")

    cliques = extract_cliques_from_colors(result.color_assignment)
    validate_cliques(graph, cliques)

    clique_count = len(cliques)
    print(f"clique_count: {clique_count}")
    print(f"clique_sizes: {[len(clique) for clique in cliques]}")
    print(f"objective_value: {result.clique_count}")
    print(f"optimality_proven: {str(result.optimality_proven).lower()}")
    print(f"best_proved_lower_bound: {result.best_proved_lower_bound}")
    print(f"wall_time_sec: {result.wall_time_sec:.3f}")
    print(f"conflicts: {result.conflicts}")
    print(f"branches: {result.branches}")

    if print_cliques:
        for index, clique in enumerate(cliques, start=1):
            joined = " ".join(str(vertex) for vertex in clique)
            print(f"clique[{index:03d}]: {joined}")

    return 0 if result.optimality_proven else 1


def main() -> int:
    args = parse_args()

    try:
        instance_path = resolve_instance_path(args.instance, args.benchmark_root)
        graph = parse_col_graph(instance_path)
        result = solve_minimum_clique_partition(
            graph=graph,
            time_limit=args.time_limit,
            workers=args.workers,
            log_search=args.log_search,
        )
        return print_solution(
            graph=graph,
            result=result,
            print_cliques=args.print_cliques,
        )
    except (FileNotFoundError, ValueError, AssertionError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
