// Clique Partition Library
// Provides algorithms for computing clique covers/partitions of graphs

use std::collections::{HashMap, HashSet};

/// Undirected graph represented by adjacency lists
#[derive(Debug, Clone)]
pub struct Graph {
    num_vertices: usize,
    adj: HashMap<usize, HashSet<usize>>,
}

impl Graph {
    pub fn new(num_vertices: usize) -> Self {
        let mut adj = HashMap::new();
        for v in 1..=num_vertices {
            adj.insert(v, HashSet::new());
        }
        Graph { num_vertices, adj }
    }

    pub fn add_edge(&mut self, u: usize, v: usize) {
        self.adj.get_mut(&u).unwrap().insert(v);
        self.adj.get_mut(&v).unwrap().insert(u);
    }

    pub fn num_vertices(&self) -> usize {
        self.num_vertices
    }

    pub fn degree(&self, v: usize) -> usize {
        self.adj.get(&v).map_or(0, |neighbors| neighbors.len())
    }

    pub fn neighbors(&self, v: usize) -> &HashSet<usize> {
        self.adj.get(&v).unwrap()
    }

    pub fn has_edge(&self, u: usize, v: usize) -> bool {
        self.adj.get(&u).map_or(false, |neighbors| neighbors.contains(&v))
    }

    pub fn vertices(&self) -> Vec<usize> {
        (1..=self.num_vertices).collect()
    }
}

/// Check if vertex v can be added to clique (adjacent to all members)
pub fn can_add_to_clique(graph: &Graph, clique: &[usize], v: usize) -> bool {
    clique.iter().all(|&w| graph.neighbors(v).contains(&w))
}

/// Algorithm 2: Greedy Clique Cover
///
/// Returns a clique partition C = {C1, C2, ..., Cn} where each Ci is a clique
/// and the union of all Ci equals V (the vertex set).
pub fn find_clique_cover(graph: &Graph) -> Vec<Vec<usize>> {
    // Sort vertices by degree in descending order
    let mut vertices = graph.vertices();
    vertices.sort_by(|a, b| graph.degree(*b).cmp(&graph.degree(*a)));

    let mut marked: HashSet<usize> = HashSet::new();
    let mut clique_cover: Vec<Vec<usize>> = Vec::new();

    for v in vertices {
        // Skip if already marked
        if marked.contains(&v) {
            continue;
        }

        // Start a new clique with v
        let mut clique: Vec<usize> = vec![v];
        marked.insert(v);

        // Get candidates: neighbors of v sorted by degree (descending)
        let mut candidate: Vec<usize> = graph
            .neighbors(v)
            .iter()
            .copied()
            .collect();
        candidate.sort_by(|a, b| graph.degree(*b).cmp(&graph.degree(*a)));

        // Greedily extend the clique
        for u in candidate.iter() {
            if marked.contains(u) {
                continue;
            }

            // Check if u is adjacent to all vertices in current clique
            let is_adjacent_to_all = clique.iter().all(|&w| graph.neighbors(*u).contains(&w));

            if is_adjacent_to_all {
                clique.push(*u);
                marked.insert(*u);
            }
        }

        clique_cover.push(clique);
    }

    clique_cover
}

/// Greedy Clique Cover with vertex ID ordering (matches Scala IsrSolverTjOrderClique01)
///
/// Vertices are processed in ascending order by ID (not by degree).
/// Within a clique, candidates are sorted by degree descending.
pub fn find_clique_cover_by_id(graph: &Graph) -> Vec<Vec<usize>> {
    // Sort vertices by ID in ascending order (natural order)
    let mut vertices = graph.vertices();
    vertices.sort();

    let mut marked: HashSet<usize> = HashSet::new();
    let mut clique_cover: Vec<Vec<usize>> = Vec::new();

    for v in vertices {
        // Skip if already marked
        if marked.contains(&v) {
            continue;
        }

        // Start a new clique with v
        let mut clique: Vec<usize> = vec![v];
        marked.insert(v);

        // Get candidates: neighbors of v sorted by degree (descending)
        let mut candidate: Vec<usize> = graph
            .neighbors(v)
            .iter()
            .copied()
            .filter(|u| !marked.contains(u))
            .collect();
        candidate.sort_by(|a, b| graph.degree(*b).cmp(&graph.degree(*a)));

        // Greedily extend the clique
        while !candidate.is_empty() {
            let u = candidate[0];
            clique.push(u);
            marked.insert(u);

            // Filter remaining candidates: must be adjacent to all in clique
            candidate = candidate[1..]
                .iter()
                .copied()
                .filter(|&w| clique.iter().all(|&c| graph.neighbors(w).contains(&c)))
                .collect();
        }

        clique_cover.push(clique);
    }

    clique_cover
}

/// Estimate max clique size using greedy approach
fn estimate_max_clique_size(graph: &Graph) -> usize {
    let mut max_size = 1;
    let mut vertices = graph.vertices();
    vertices.sort_by(|a, b| graph.degree(*b).cmp(&graph.degree(*a)));

    for &start in vertices.iter().take(10) {
        let mut clique = vec![start];
        let mut candidates: Vec<usize> = graph
            .neighbors(start)
            .iter()
            .copied()
            .collect();
        candidates.sort_by(|a, b| graph.degree(*b).cmp(&graph.degree(*a)));

        for &u in &candidates {
            if clique.iter().all(|&w| graph.neighbors(u).contains(&w)) {
                clique.push(u);
            }
        }
        max_size = max_size.max(clique.len());
    }
    max_size
}

/// Balanced Clique Cover Algorithm
///
/// Tries to minimize the number of cliques while keeping sizes balanced.
/// Uses Best-Fit Decreasing strategy with rebalancing.
pub fn find_balanced_clique_cover(graph: &Graph) -> Vec<Vec<usize>> {
    let n = graph.num_vertices;
    if n == 0 {
        return vec![];
    }

    // Estimate target clique size
    let target_size = estimate_max_clique_size(graph);
    let _target_num_cliques = (n + target_size - 1) / target_size;

    // Sort vertices by degree (descending)
    let mut vertices = graph.vertices();
    vertices.sort_by(|a, b| graph.degree(*b).cmp(&graph.degree(*a)));

    let mut cliques: Vec<Vec<usize>> = Vec::new();
    let mut vertex_to_clique: HashMap<usize, usize> = HashMap::new();

    // Phase 1: Initial assignment using Best-Fit strategy
    for v in vertices.iter().copied() {
        // Find all cliques that can accept this vertex
        let mut best_clique_idx: Option<usize> = None;
        let mut best_score = i64::MIN;

        for (idx, clique) in cliques.iter().enumerate() {
            if can_add_to_clique(graph, clique, v) {
                // Score: prefer cliques that are below target size
                // and among those, prefer smaller ones (to balance)
                let size = clique.len();
                let score = if size < target_size {
                    // Below target: prioritize filling up
                    (target_size - size) as i64 * 1000 - size as i64
                } else {
                    // At or above target: deprioritize
                    -1000 - size as i64
                };

                if score > best_score {
                    best_score = score;
                    best_clique_idx = Some(idx);
                }
            }
        }

        match best_clique_idx {
            Some(idx) => {
                cliques[idx].push(v);
                vertex_to_clique.insert(v, idx);
            }
            None => {
                // Create new clique
                let idx = cliques.len();
                cliques.push(vec![v]);
                vertex_to_clique.insert(v, idx);
            }
        }
    }

    // Phase 2: Rebalancing - try to merge small cliques
    let mut improved = true;
    while improved {
        improved = false;

        // Sort cliques by size (ascending)
        let mut clique_indices: Vec<usize> = (0..cliques.len()).collect();
        clique_indices.sort_by_key(|&i| cliques[i].len());

        for &small_idx in &clique_indices {
            if cliques[small_idx].is_empty() {
                continue;
            }

            // Try to move each vertex from small clique to a larger one
            let vertices_to_try: Vec<usize> = cliques[small_idx].clone();

            for v in vertices_to_try {
                let mut best_target: Option<usize> = None;
                let mut best_target_size = usize::MAX;

                for (target_idx, target_clique) in cliques.iter().enumerate() {
                    if target_idx == small_idx || target_clique.is_empty() {
                        continue;
                    }

                    if can_add_to_clique(graph, target_clique, v) {
                        // Prefer moving to cliques that are smaller (for balance)
                        // but still larger than current clique
                        if target_clique.len() >= cliques[small_idx].len()
                            && target_clique.len() < best_target_size
                        {
                            best_target = Some(target_idx);
                            best_target_size = target_clique.len();
                        }
                    }
                }

                if let Some(target_idx) = best_target {
                    // Move vertex
                    cliques[small_idx].retain(|&x| x != v);
                    cliques[target_idx].push(v);
                    vertex_to_clique.insert(v, target_idx);
                    improved = true;
                }
            }
        }
    }

    // Phase 3: Remove empty cliques and sort by size (descending)
    cliques.retain(|c| !c.is_empty());
    cliques.sort_by(|a, b| b.len().cmp(&a.len()));

    cliques
}

/// Balanced Clique Cover with diversity from previous partition
///
/// Tries to find a different balanced clique cover by penalizing vertices
/// that were in the same clique in the previous partition.
/// Key difference: when extending a clique, prefer candidates from DIFFERENT
/// previous cliques than current clique members.
pub fn find_balanced_clique_cover_diverse(
    graph: &Graph,
    prev_partition: &[Vec<usize>],
) -> Vec<Vec<usize>> {
    let n = graph.num_vertices;
    if n == 0 {
        return vec![];
    }

    // Build reverse mapping: vertex -> (clique index, position within clique) in previous partition
    let mut vertex_to_prev_clique: HashMap<usize, usize> = HashMap::new();
    let mut vertex_to_prev_position: HashMap<usize, usize> = HashMap::new();
    for (clique_idx, clique) in prev_partition.iter().enumerate() {
        for (pos, &v) in clique.iter().enumerate() {
            vertex_to_prev_clique.insert(v, clique_idx);
            vertex_to_prev_position.insert(v, pos);
        }
    }

    // Sort vertices by degree ASCENDING for diverse partition
    // This picks corner/edge vertices first, which form column-like cliques
    // when we penalize same-row (same-prev-clique) vertices
    let mut vertices = graph.vertices();
    vertices.sort_by(|a, b| graph.degree(*a).cmp(&graph.degree(*b)));

    let mut marked: HashSet<usize> = HashSet::new();
    let mut clique_cover: Vec<Vec<usize>> = Vec::new();

    for v in vertices {
        if marked.contains(&v) {
            continue;
        }

        // Start a new clique with v
        let mut clique: Vec<usize> = vec![v];
        marked.insert(v);

        // Collect the previous clique indices of current clique members
        let mut clique_prev_indices: HashSet<usize> = HashSet::new();
        if let Some(&idx) = vertex_to_prev_clique.get(&v) {
            clique_prev_indices.insert(idx);
        }

        // Get target position: same position as starter in its previous clique
        let target_position = vertex_to_prev_position.get(&v).copied();

        // Get candidates: neighbors of v that are not yet marked
        let mut candidates: Vec<usize> = graph
            .neighbors(v)
            .iter()
            .copied()
            .filter(|u| !marked.contains(u))
            .collect();

        // Sort candidates: prioritize those from DIFFERENT previous cliques,
        // then prefer those at the SAME position within their previous clique
        candidates.sort_by(|&a, &b| {
            let a_prev = vertex_to_prev_clique.get(&a).copied();
            let b_prev = vertex_to_prev_clique.get(&b).copied();

            // Count overlap with current clique's previous cliques
            let a_overlap = if let Some(ap) = a_prev {
                if clique_prev_indices.contains(&ap) { 1 } else { 0 }
            } else { 0 };
            let b_overlap = if let Some(bp) = b_prev {
                if clique_prev_indices.contains(&bp) { 1 } else { 0 }
            } else { 0 };

            // Position match: prefer candidates at same position as starter
            let a_pos = vertex_to_prev_position.get(&a).copied();
            let b_pos = vertex_to_prev_position.get(&b).copied();
            let a_pos_match = if a_pos == target_position { 0 } else { 1 };
            let b_pos_match = if b_pos == target_position { 0 } else { 1 };

            // Prefer: 1) different prev clique, 2) same position, 3) lower degree
            match a_overlap.cmp(&b_overlap) {
                std::cmp::Ordering::Equal => match a_pos_match.cmp(&b_pos_match) {
                    std::cmp::Ordering::Equal => graph.degree(a).cmp(&graph.degree(b)),
                    other => other,
                },
                other => other,
            }
        });

        // Greedily extend the clique, re-sorting after each addition
        while !candidates.is_empty() {
            // Find first candidate that can be added
            let mut added = false;
            for i in 0..candidates.len() {
                let u = candidates[i];
                if can_add_to_clique(graph, &clique, u) {
                    clique.push(u);
                    marked.insert(u);
                    if let Some(&idx) = vertex_to_prev_clique.get(&u) {
                        clique_prev_indices.insert(idx);
                    }
                    candidates.remove(i);
                    added = true;

                    // Re-sort remaining candidates based on updated clique
                    candidates.sort_by(|&a, &b| {
                        let a_prev = vertex_to_prev_clique.get(&a).copied();
                        let b_prev = vertex_to_prev_clique.get(&b).copied();
                        let a_overlap = if let Some(ap) = a_prev {
                            if clique_prev_indices.contains(&ap) { 1 } else { 0 }
                        } else { 0 };
                        let b_overlap = if let Some(bp) = b_prev {
                            if clique_prev_indices.contains(&bp) { 1 } else { 0 }
                        } else { 0 };

                        // Position match
                        let a_pos = vertex_to_prev_position.get(&a).copied();
                        let b_pos = vertex_to_prev_position.get(&b).copied();
                        let a_pos_match = if a_pos == target_position { 0 } else { 1 };
                        let b_pos_match = if b_pos == target_position { 0 } else { 1 };

                        // Prefer: 1) different prev clique, 2) same position, 3) lower degree
                        match a_overlap.cmp(&b_overlap) {
                            std::cmp::Ordering::Equal => match a_pos_match.cmp(&b_pos_match) {
                                std::cmp::Ordering::Equal => graph.degree(a).cmp(&graph.degree(b)),
                                other => other,
                            },
                            other => other,
                        }
                    });
                    break;
                }
            }
            if !added {
                break;
            }

            // Filter candidates that are still adjacent to all clique members
            candidates.retain(|&w| can_add_to_clique(graph, &clique, w));
        }

        clique_cover.push(clique);
    }

    // Phase 2: Swap to maximize diversity
    // Try to move vertices so that pairs from the same previous clique are separated
    let mut improved = true;
    while improved {
        improved = false;

        // Build current clique membership
        let mut vertex_to_clique: HashMap<usize, usize> = HashMap::new();
        for (i, clique) in clique_cover.iter().enumerate() {
            for &v in clique {
                vertex_to_clique.insert(v, i);
            }
        }

        // For each clique, try to move vertices to reduce same-prev-clique pairs
        for ci in 0..clique_cover.len() {
            let clique = clique_cover[ci].clone();

            for &v in &clique {
                let v_prev = vertex_to_prev_clique.get(&v).copied();

                // Count how many in current clique share previous clique with v
                let same_prev_in_current: usize = clique
                    .iter()
                    .filter(|&&u| u != v && vertex_to_prev_clique.get(&u) == v_prev.as_ref())
                    .count();

                if same_prev_in_current == 0 {
                    continue; // Already diverse
                }

                // Try to find a better clique for v
                let mut best_target: Option<usize> = None;
                let mut best_same_prev = same_prev_in_current;

                for (ti, target) in clique_cover.iter().enumerate() {
                    if ti == ci {
                        continue;
                    }

                    // Check if v can join target clique
                    if !can_add_to_clique(graph, target, v) {
                        continue;
                    }

                    // Count same-prev-clique vertices in target
                    let same_prev_in_target: usize = target
                        .iter()
                        .filter(|&&u| vertex_to_prev_clique.get(&u) == v_prev.as_ref())
                        .count();

                    // Move if it reduces same-prev pairs
                    if same_prev_in_target < best_same_prev {
                        best_same_prev = same_prev_in_target;
                        best_target = Some(ti);
                    }
                }

                if let Some(ti) = best_target {
                    // Move v from ci to ti
                    clique_cover[ci].retain(|&x| x != v);
                    clique_cover[ti].push(v);
                    improved = true;
                    break; // Restart after modification
                }
            }

            if improved {
                break;
            }
        }
    }

    // Phase 3: Remove empty cliques and sort by size (descending)
    clique_cover.retain(|c| !c.is_empty());
    clique_cover.sort_by(|a, b| b.len().cmp(&a.len()));

    clique_cover
}

/// Edge Clique Cover Algorithm
///
/// Returns a collection of cliques C = {C1, C2, ..., Cn} such that every edge
/// in the graph is contained in at least one clique Ci.
/// Uses greedy approach: for each uncovered edge, find a maximal clique containing it.
pub fn find_edge_clique_cover(graph: &Graph) -> Vec<Vec<usize>> {
    // Collect all edges
    let mut uncovered_edges: HashSet<(usize, usize)> = HashSet::new();
    for u in 1..=graph.num_vertices {
        for &v in graph.neighbors(u) {
            if u < v {
                uncovered_edges.insert((u, v));
            }
        }
    }

    let mut clique_cover: Vec<Vec<usize>> = Vec::new();

    // Process edges in order of endpoint degree sum (higher first for larger cliques)
    let mut edge_list: Vec<(usize, usize)> = uncovered_edges.iter().copied().collect();
    edge_list.sort_by(|&(u1, v1), &(u2, v2)| {
        let deg1 = graph.degree(u1) + graph.degree(v1);
        let deg2 = graph.degree(u2) + graph.degree(v2);
        deg2.cmp(&deg1)
    });

    for (u, v) in edge_list {
        // Skip if already covered
        if !uncovered_edges.contains(&(u.min(v), u.max(v))) {
            continue;
        }

        // Find maximal clique containing edge (u, v)
        let clique = find_maximal_clique_containing_edge(graph, u, v);

        // Mark all edges in the clique as covered
        for i in 0..clique.len() {
            for j in (i + 1)..clique.len() {
                let a = clique[i].min(clique[j]);
                let b = clique[i].max(clique[j]);
                uncovered_edges.remove(&(a, b));
            }
        }

        clique_cover.push(clique);
    }

    // Sort cliques by size (descending)
    clique_cover.sort_by(|a, b| b.len().cmp(&a.len()));

    clique_cover
}

/// Find a maximal clique containing the edge (u, v)
fn find_maximal_clique_containing_edge(graph: &Graph, u: usize, v: usize) -> Vec<usize> {
    let mut clique = vec![u, v];

    // Candidates: vertices adjacent to both u and v
    let neighbors_u = graph.neighbors(u);
    let neighbors_v = graph.neighbors(v);
    let mut candidates: Vec<usize> = neighbors_u
        .intersection(neighbors_v)
        .copied()
        .collect();

    // Sort by degree (descending) for better cliques
    candidates.sort_by(|a, b| graph.degree(*b).cmp(&graph.degree(*a)));

    // Greedily extend the clique
    for w in candidates {
        if can_add_to_clique(graph, &clique, w) {
            clique.push(w);
        }
    }

    clique
}

/// Verify that the edge clique cover covers all edges
pub fn verify_edge_clique_cover(graph: &Graph, clique_cover: &[Vec<usize>]) -> bool {
    // Collect all covered edges
    let mut covered_edges: HashSet<(usize, usize)> = HashSet::new();
    for clique in clique_cover {
        // Verify it's a valid clique
        for i in 0..clique.len() {
            for j in (i + 1)..clique.len() {
                let u = clique[i];
                let v = clique[j];
                if !graph.has_edge(u, v) {
                    return false; // Not a valid clique
                }
                let a = u.min(v);
                let b = u.max(v);
                covered_edges.insert((a, b));
            }
        }
    }

    // Check all edges are covered
    for u in 1..=graph.num_vertices() {
        for &v in graph.neighbors(u) {
            if u < v && !covered_edges.contains(&(u, v)) {
                return false; // Edge not covered
            }
        }
    }

    true
}

/// Verify that the clique cover is valid
pub fn verify_clique_cover(graph: &Graph, clique_cover: &[Vec<usize>]) -> bool {
    // Check that all vertices are covered exactly once
    let mut covered: HashSet<usize> = HashSet::new();
    for clique in clique_cover {
        for &v in clique {
            if covered.contains(&v) {
                return false;
            }
            covered.insert(v);
        }
    }

    if covered.len() != graph.num_vertices {
        return false;
    }

    // Check that each set is actually a clique
    for clique in clique_cover {
        for (j, &u) in clique.iter().enumerate() {
            for &v in clique.iter().skip(j + 1) {
                if !graph.neighbors(u).contains(&v) {
                    return false;
                }
            }
        }
    }

    true
}

/// Statistics about a clique cover
#[derive(Debug, Clone)]
pub struct Stats {
    pub num_cliques: usize,
    pub min_size: usize,
    pub max_size: usize,
    pub median_size: f64,
    pub avg_size: f64,
}

pub fn compute_stats(clique_cover: &[Vec<usize>]) -> Stats {
    let mut sizes: Vec<usize> = clique_cover.iter().map(|c| c.len()).collect();
    let num_cliques = sizes.len();

    if sizes.is_empty() {
        return Stats {
            num_cliques: 0,
            min_size: 0,
            max_size: 0,
            median_size: 0.0,
            avg_size: 0.0,
        };
    }

    sizes.sort();

    let min_size = sizes[0];
    let max_size = sizes[sizes.len() - 1];
    let total: usize = sizes.iter().sum();
    let avg_size = total as f64 / sizes.len() as f64;

    // Median
    let median_size = if sizes.len() % 2 == 0 {
        (sizes[sizes.len() / 2 - 1] + sizes[sizes.len() / 2]) as f64 / 2.0
    } else {
        sizes[sizes.len() / 2] as f64
    };

    Stats {
        num_cliques,
        min_size,
        max_size,
        median_size,
        avg_size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_graph_new() {
        let g = Graph::new(5);
        assert_eq!(g.num_vertices(), 5);
    }

    #[test]
    fn test_graph_add_edge() {
        let mut g = Graph::new(5);
        g.add_edge(1, 2);
        assert!(g.has_edge(1, 2));
        assert!(g.has_edge(2, 1));
        assert!(!g.has_edge(1, 3));
    }

    #[test]
    fn test_clique_cover_triangle() {
        let mut g = Graph::new(3);
        g.add_edge(1, 2);
        g.add_edge(2, 3);
        g.add_edge(1, 3);

        let cover = find_clique_cover(&g);
        assert_eq!(cover.len(), 1);
        assert_eq!(cover[0].len(), 3);
        assert!(verify_clique_cover(&g, &cover));
    }

    #[test]
    fn test_clique_cover_independent() {
        let g = Graph::new(3);  // No edges - independent set

        let cover = find_clique_cover(&g);
        assert_eq!(cover.len(), 3);  // Each vertex is its own clique
        assert!(verify_clique_cover(&g, &cover));
    }
}

#[test]
fn test_clique_cover_dsjr500() {
    use std::collections::HashSet;
    
    // Parse graph
    let content = std::fs::read_to_string(
        "/home/soh/02_prog/srip/benchmark/2022benchmark/benchmark/color04/DSJR500.1.col"
    ).unwrap();
    
    let mut n = 0;
    let mut g: Option<Graph> = None;
    
    for line in content.lines() {
        if line.starts_with("p ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            n = parts[1].parse().unwrap();
            g = Some(Graph::new(n));
        } else if line.starts_with("e ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let u: usize = parts[1].parse().unwrap();
            let v: usize = parts[2].parse().unwrap();
            g.as_mut().unwrap().add_edge(u, v);
        }
    }
    
    let g = g.unwrap();
    
    let cliques_by_id = find_clique_cover_by_id(&g);
    let cliques_by_degree = find_clique_cover(&g);
    
    println!("DSJR500.1 clique cover:");
    println!("  By ID order: {} cliques", cliques_by_id.len());
    println!("  By degree order: {} cliques", cliques_by_degree.len());
    
    // Verify covers all vertices
    let mut covered: HashSet<usize> = HashSet::new();
    for clique in &cliques_by_id {
        for &v in clique {
            covered.insert(v);
        }
    }
    assert_eq!(covered.len(), n);
}

#[test]
fn test_balanced_clique_cover_diverse() {
    use std::collections::HashSet;

    // Parse graph
    let content = std::fs::read_to_string(
        "/home/soh/02_prog/srip/benchmark/2022benchmark/benchmark/color04/DSJR500.1.col"
    ).unwrap();

    let mut n = 0;
    let mut g: Option<Graph> = None;

    for line in content.lines() {
        if line.starts_with("p ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            n = parts[1].parse().unwrap();
            g = Some(Graph::new(n));
        } else if line.starts_with("e ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let u: usize = parts[1].parse().unwrap();
            let v: usize = parts[2].parse().unwrap();
            g.as_mut().unwrap().add_edge(u, v);
        }
    }

    let g = g.unwrap();

    // Get original balanced clique cover
    let cliques1 = find_balanced_clique_cover(&g);
    println!("Original balanced clique cover: {} cliques", cliques1.len());

    // Get diverse clique cover
    let cliques2 = find_balanced_clique_cover_diverse(&g, &cliques1);
    println!("Diverse clique cover: {} cliques", cliques2.len());

    // Verify both are valid
    assert!(verify_clique_cover(&g, &cliques1));
    assert!(verify_clique_cover(&g, &cliques2));

    // Count how many vertices are in the same clique in both partitions
    let mut vertex_to_clique1: HashMap<usize, usize> = HashMap::new();
    for (i, clique) in cliques1.iter().enumerate() {
        for &v in clique {
            vertex_to_clique1.insert(v, i);
        }
    }

    let mut vertex_to_clique2: HashMap<usize, usize> = HashMap::new();
    for (i, clique) in cliques2.iter().enumerate() {
        for &v in clique {
            vertex_to_clique2.insert(v, i);
        }
    }

    // Count pairs that are together in both partitions
    let mut same_pairs = 0;
    let mut total_pairs = 0;
    for clique in &cliques1 {
        for i in 0..clique.len() {
            for j in (i+1)..clique.len() {
                let u = clique[i];
                let v = clique[j];
                total_pairs += 1;
                if vertex_to_clique2.get(&u) == vertex_to_clique2.get(&v) {
                    same_pairs += 1;
                }
            }
        }
    }

    println!("Pairs in same clique in both: {} / {} ({:.1}%)",
             same_pairs, total_pairs,
             100.0 * same_pairs as f64 / total_pairs as f64);

    // The diverse partition should have fewer same pairs
    // (unless the graph structure forces them together)
}
