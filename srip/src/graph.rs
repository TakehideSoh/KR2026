// Graph module for ISRP

use std::collections::HashSet;

pub struct Graph {
    node_count: usize,
    edges: HashSet<(usize, usize)>,
}

impl Graph {
    pub fn new(node_count: usize) -> Self {
        Graph {
            node_count,
            edges: HashSet::new(),
        }
    }

    pub fn node_count(&self) -> usize {
        self.node_count
    }

    pub fn add_edge(&mut self, u: usize, v: usize) {
        let (a, b) = if u < v { (u, v) } else { (v, u) };
        self.edges.insert((a, b));
    }

    pub fn has_edge(&self, u: usize, v: usize) -> bool {
        let (a, b) = if u < v { (u, v) } else { (v, u) };
        self.edges.contains(&(a, b))
    }

    pub fn neighbors(&self, u: usize) -> Vec<usize> {
        self.edges
            .iter()
            .filter_map(|&(a, b)| {
                if a == u {
                    Some(b)
                } else if b == u {
                    Some(a)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn edges(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.edges.iter().copied()
    }

    pub fn from_col(content: &str) -> Result<Self, String> {
        let mut graph: Option<Graph> = None;

        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.is_empty() {
                continue;
            }

            match parts[0] {
                "p" => {
                    if parts.len() < 3 {
                        return Err("Invalid problem line".to_string());
                    }
                    let node_count: usize = parts[1].parse().map_err(|_| "Invalid node count")?;
                    graph = Some(Graph::new(node_count));
                }
                "e" => {
                    if parts.len() < 3 {
                        return Err("Invalid edge line".to_string());
                    }
                    let u: usize = parts[1].parse().map_err(|_| "Invalid node")?;
                    let v: usize = parts[2].parse().map_err(|_| "Invalid node")?;
                    if let Some(ref mut g) = graph {
                        g.add_edge(u, v);
                    } else {
                        return Err("Edge before problem line".to_string());
                    }
                }
                _ => {}
            }
        }

        graph.ok_or_else(|| "No problem line found".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_graph() {
        let g = Graph::new(5);
        assert_eq!(g.node_count(), 5);
    }

    #[test]
    fn test_add_edge() {
        let mut g = Graph::new(5);
        g.add_edge(1, 2);
        assert!(g.has_edge(1, 2));
        assert!(g.has_edge(2, 1)); // undirected
    }

    #[test]
    fn test_neighbors() {
        let mut g = Graph::new(5);
        g.add_edge(1, 2);
        g.add_edge(1, 3);
        let mut neighbors = g.neighbors(1);
        neighbors.sort();
        assert_eq!(neighbors, vec![2, 3]);
    }

    #[test]
    fn test_parse_col() {
        let content = "p 7 7\ne 1 2\ne 1 3\n";
        let g = Graph::from_col(content).unwrap();
        assert_eq!(g.node_count(), 7);
        assert!(g.has_edge(1, 2));
        assert!(g.has_edge(1, 3));
        assert!(!g.has_edge(2, 3));
    }

    #[test]
    fn test_parse_col_benchmark() {
        // hc-toyyes-01.col content
        let content = "p 7 7\ne 1 2\ne 1 3\ne 2 7\ne 3 4\ne 3 5\ne 4 6\ne 5 6\n";
        let g = Graph::from_col(content).unwrap();
        assert_eq!(g.node_count(), 7);
        assert!(g.has_edge(1, 2));
        assert!(g.has_edge(2, 7));
        assert!(g.has_edge(5, 6));
        assert!(!g.has_edge(1, 7));
    }
}
