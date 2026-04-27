// ISRP module - Independent Set Reconfiguration Problem

use crate::Graph;
use std::collections::HashSet;

pub struct ISRP {
    graph: Graph,
    start: HashSet<usize>,
    goal: HashSet<usize>,
}

impl ISRP {
    pub fn new(graph: Graph, start: HashSet<usize>, goal: HashSet<usize>) -> Self {
        ISRP { graph, start, goal }
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub fn start(&self) -> &HashSet<usize> {
        &self.start
    }

    pub fn goal(&self) -> &HashSet<usize> {
        &self.goal
    }

    pub fn k(&self) -> usize {
        self.start.len()
    }

    pub fn from_contents(col_content: &str, dat_content: &str) -> Result<Self, String> {
        let graph = Graph::from_col(col_content)?;
        let (start, goal) = Self::parse_dat(dat_content)?;
        Ok(ISRP::new(graph, start, goal))
    }

    pub fn parse_dat(content: &str) -> Result<(HashSet<usize>, HashSet<usize>), String> {
        let mut start: Option<HashSet<usize>> = None;
        let mut goal: Option<HashSet<usize>> = None;

        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.is_empty() {
                continue;
            }

            match parts[0] {
                "s" => {
                    let nodes: Result<HashSet<usize>, _> = parts[1..]
                        .iter()
                        .map(|s| s.parse::<usize>())
                        .collect();
                    start = Some(nodes.map_err(|_| "Invalid start node")?);
                }
                "t" => {
                    let nodes: Result<HashSet<usize>, _> = parts[1..]
                        .iter()
                        .map(|s| s.parse::<usize>())
                        .collect();
                    goal = Some(nodes.map_err(|_| "Invalid goal node")?);
                }
                _ => {}
            }
        }

        match (start, goal) {
            (Some(s), Some(g)) => Ok((s, g)),
            (None, _) => Err("No start line found".to_string()),
            (_, None) => Err("No goal line found".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_isrp() {
        let mut g = Graph::new(7);
        g.add_edge(1, 2);
        g.add_edge(1, 3);

        let start: HashSet<usize> = [3, 6, 7].into_iter().collect();
        let goal: HashSet<usize> = [4, 5, 7].into_iter().collect();

        let isrp = ISRP::new(g, start.clone(), goal.clone());

        assert_eq!(isrp.graph().node_count(), 7);
        assert_eq!(isrp.start(), &start);
        assert_eq!(isrp.goal(), &goal);
    }

    #[test]
    fn test_parse_dat() {
        let content = "s 3 6 7\nt 4 5 7\n";
        let (start, goal) = ISRP::parse_dat(content).unwrap();

        let expected_start: HashSet<usize> = [3, 6, 7].into_iter().collect();
        let expected_goal: HashSet<usize> = [4, 5, 7].into_iter().collect();

        assert_eq!(start, expected_start);
        assert_eq!(goal, expected_goal);
    }

    #[test]
    fn test_from_contents() {
        // hc-toyyes-01.col
        let col_content = "p 7 7\ne 1 2\ne 1 3\ne 2 7\ne 3 4\ne 3 5\ne 4 6\ne 5 6\n";
        // hc-toyyes-01_01.dat
        let dat_content = "s 3 6 7\nt 4 5 7\n";

        let isrp = ISRP::from_contents(col_content, dat_content).unwrap();

        assert_eq!(isrp.graph().node_count(), 7);
        assert!(isrp.graph().has_edge(1, 2));

        let expected_start: HashSet<usize> = [3, 6, 7].into_iter().collect();
        let expected_goal: HashSet<usize> = [4, 5, 7].into_iter().collect();
        assert_eq!(isrp.start(), &expected_start);
        assert_eq!(isrp.goal(), &expected_goal);
    }
}
