#!/usr/bin/env python3
"""
Generator for ISR Clique Instances (Version 12)

Creates instances for n = 5, 10, 15, ..., 300
- Graph: n cliques of size n
  - Two high-degree vertices per clique (offsets 0 and 1)
  - External edges form a single cycle over these 2n vertices:
    A_i -- B_{i+1} (mod n)
  - Each high-degree vertex has degree n (n-1 internal + 1 external)
- Instance:
  - Start: one token per clique, all on A_i (offset 0)
  - Target: clique 0 uses a low-degree vertex (offset 2),
            all other cliques use B_i (offset 1)

Output files:
- cliqueXXX.col: Graph in DIMACS format
- cliqueXXX_01.dat: ISR instance (start/target)
"""

import os


def vid(n, clique_idx, offset):
    """1-indexed vertex id for (clique, offset)."""
    return clique_idx * n + offset + 1


def generate_graph(n):
    """
    Generate n cliques with a single external cycle on high-degree vertices.
    Returns edges as list of (u, v) tuples (1-indexed for DIMACS).
    """
    edges = []

    # Clique edges
    for i in range(n):
        for j in range(n):
            for k in range(j + 1, n):
                u = i * n + j + 1
                v = i * n + k + 1
                edges.append((u, v))

    # External cycle: A_i (offset 0) -- B_{i+1} (offset 1)
    for i in range(n):
        u = vid(n, i, 0)
        v = vid(n, (i + 1) % n, 1)
        edges.append((u, v))

    return edges


def generate_isr_instance(n):
    """
    Start: all A_i (offset 0).
    Target: clique 0 uses low-degree offset 2, others use B_i (offset 1).
    This keeps start/target disjoint while preserving independence.
    """
    start = [vid(n, i, 0) for i in range(n)]
    target = [vid(n, i, 1) for i in range(n)]
    target[0] = vid(n, 0, 2)
    return start, target


def write_dimacs_graph(filename, n, edges):
    """Write graph in .col format (SRIP compatible)."""
    num_vertices = n * n
    num_edges = len(edges)
    with open(filename, "w") as f:
        f.write(f"p {num_vertices} {num_edges}\n")
        for u, v in edges:
            f.write(f"e {u} {v}\n")


def write_instance(filename, start, target):
    """Write ISR instance in .dat format (SRIP compatible)."""
    with open(filename, "w") as f:
        f.write(f"s {' '.join(map(str, start))}\n")
        f.write(f"t {' '.join(map(str, target))}\n")


def verify_independent_set(edges, vertices):
    """Verify that vertices form an independent set."""
    edge_set = set(edges) | set((v, u) for u, v in edges)
    for u in vertices:
        for v in vertices:
            if u < v and (u, v) in edge_set:
                return False, (u, v)
    return True, None


def main():
    output_dir = os.path.dirname(os.path.abspath(__file__))
    os.makedirs(output_dir, exist_ok=True)

    print("=" * 70)
    print("Generating Clique ISR Instances (Version 12 - 2 high-degree cycle)")
    print("=" * 70)
    print(f"Output directory: {output_dir}")
    print()

    n_values = list(range(5, 301, 5))
    results = []

    for n in n_values:
        if n < 3:
            continue

        graph_file = os.path.join(output_dir, f"clique{n:03d}.col")
        instance_file = os.path.join(output_dir, f"clique{n:03d}_01.dat")

        if os.path.exists(graph_file) and os.path.exists(instance_file):
            continue

        edges = generate_graph(n)
        start, target = generate_isr_instance(n)

        valid_s, err_s = verify_independent_set(edges, start)
        valid_t, err_t = verify_independent_set(edges, target)
        disjoint = len(set(start) & set(target)) == 0

        write_dimacs_graph(graph_file, n, edges)
        write_instance(instance_file, start, target)

        status = "OK" if (valid_s and valid_t) else "ERROR"
        results.append({
            "n": n,
            "vertices": n * n,
            "edges": len(edges),
            "valid_start": valid_s,
            "valid_target": valid_t,
            "disjoint": disjoint,
            "status": status,
            "err_s": err_s,
            "err_t": err_t,
        })

        if n <= 50 or n % 50 == 0:
            print(f"n={n:3d}: V={n*n:5d}, E={len(edges):6d}, "
                  f"start={'OK' if valid_s else 'NG'}, "
                  f"target={'OK' if valid_t else 'NG'}, "
                  f"disjoint={'OK' if disjoint else 'NG'} -> {status}")
            if not valid_s:
                print(f"  Start error: vertices {err_s} are adjacent")
            if not valid_t:
                print(f"  Target error: vertices {err_t} are adjacent")

    print()
    print("=" * 70)
    print("Summary")
    print("=" * 70)
    ok_count = sum(1 for r in results if r["status"] == "OK")
    print(f"Total instances: {len(results)}")
    print(f"Successful: {ok_count}")
    print(f"Failed: {len(results) - ok_count}")
    print()
    print(f"Files created in: {output_dir}")
    print(f"  - clique005.col to clique300.col (graph files)")
    print(f"  - clique005_01.dat to clique300_01.dat (instance files)")


if __name__ == "__main__":
    main()
