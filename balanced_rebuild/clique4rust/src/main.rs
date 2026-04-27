// CLI wrapper for clique partition algorithms

use clique_partition::{
    Graph, find_clique_cover, find_balanced_clique_cover,
    verify_clique_cover, compute_stats
};
use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader};

/// Parse DIMACS format graph file
fn parse_dimacs(filename: &str) -> Result<Graph, Box<dyn std::error::Error>> {
    let file = File::open(filename)?;
    let reader = BufReader::new(file);

    let mut graph: Option<Graph> = None;

    for line in reader.lines() {
        let line = line?;
        let line = line.trim();

        if line.is_empty() {
            continue;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "c" => {
                // Comment line, skip
            }
            "p" => {
                // Problem line: p <num_vertices> <num_edges>
                if parts.len() >= 3 {
                    let num_vertices: usize = parts[1].parse()?;
                    graph = Some(Graph::new(num_vertices));
                }
            }
            "e" => {
                // Edge line: e <u> <v>
                if parts.len() >= 3 {
                    let u: usize = parts[1].parse()?;
                    let v: usize = parts[2].parse()?;
                    if let Some(ref mut g) = graph {
                        g.add_edge(u, v);
                    }
                }
            }
            _ => {}
        }
    }

    graph.ok_or_else(|| "No problem line found in DIMACS file".into())
}

fn print_stats(clique_cover: &[Vec<usize>]) {
    let stats = compute_stats(clique_cover);

    println!("  Num cliques: {}", stats.num_cliques);
    println!("  Min size: {}", stats.min_size);
    println!("  Max size: {}", stats.max_size);
    println!("  Median:   {:.1}", stats.median_size);
    println!("  Avg size: {:.2}", stats.avg_size);
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: {} <dimacs_file> [algorithm] [--csv]", args[0]);
        eprintln!("  algorithm: greedy (default) | balanced | both");
        eprintln!("  --csv: output in CSV format (for both mode)");
        std::process::exit(1);
    }

    let filename = &args[1];
    let algorithm = args.get(2).map(|s| s.as_str()).unwrap_or("greedy");
    let csv_mode = args.iter().any(|s| s == "--csv");

    // Parse the graph
    let graph = match parse_dimacs(filename) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Error parsing file: {}", e);
            std::process::exit(1);
        }
    };

    // CSV mode for batch processing
    if algorithm == "both" && csv_mode {
        let greedy_cover = find_clique_cover(&graph);
        let balanced_cover = find_balanced_clique_cover(&graph);

        let greedy_stats = compute_stats(&greedy_cover);
        let balanced_stats = compute_stats(&balanced_cover);

        // Output: vertices,g_num,g_min,g_max,g_med,g_avg,b_num,b_min,b_max,b_med,b_avg
        println!(
            "{},{},{},{},{:.1},{:.2},{},{},{},{:.1},{:.2}",
            graph.num_vertices(),
            greedy_stats.num_cliques,
            greedy_stats.min_size,
            greedy_stats.max_size,
            greedy_stats.median_size,
            greedy_stats.avg_size,
            balanced_stats.num_cliques,
            balanced_stats.min_size,
            balanced_stats.max_size,
            balanced_stats.median_size,
            balanced_stats.avg_size,
        );
        return;
    }

    println!("Graph loaded: {} vertices", graph.num_vertices());
    println!("Algorithm: {}", algorithm);
    println!();

    // Find clique cover
    let clique_cover = match algorithm {
        "balanced" => find_balanced_clique_cover(&graph),
        "greedy" | _ => find_clique_cover(&graph),
    };

    // Verify the result
    let is_valid = verify_clique_cover(&graph, &clique_cover);

    // Output results
    println!("Clique partition size: {}", clique_cover.len());
    println!("Valid: {}", is_valid);
    println!();
    println!("Statistics:");
    print_stats(&clique_cover);
    println!();
    println!("Cliques:");
    for (i, clique) in clique_cover.iter().enumerate() {
        println!(
            "  C{}: {:?} (size {})",
            i + 1,
            clique,
            clique.len()
        );
    }
}
