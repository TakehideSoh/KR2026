use clique_partition::{find_balanced_clique_cover, Graph as CliqueGraph};
use std::env;
use std::fs;

fn parse_col_file(content: &str) -> Option<(usize, Vec<(usize, usize)>)> {
    let mut n = 0;
    let mut edges = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('c') {
            continue;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "p" => {
                if parts.len() == 3 {
                    n = parts.get(1)?.parse().ok()?;
                } else if parts.len() >= 4 && parts.get(1) == Some(&"edge") {
                    n = parts.get(2)?.parse().ok()?;
                } else {
                    return None;
                }
            }
            "e" => {
                let u: usize = parts.get(1)?.parse().ok()?;
                let v: usize = parts.get(2)?.parse().ok()?;
                edges.push((u, v));
            }
            _ => {}
        }
    }

    Some((n, edges))
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: {} <col_file>", args[0]);
        eprintln!("       {} --batch <file_list>", args[0]);
        eprintln!("       {} --csv <col_file>...", args[0]);
        std::process::exit(1);
    }

    if args[1] == "--batch" {
        if args.len() < 3 {
            eprintln!("Usage: {} --batch <file_list>", args[0]);
            std::process::exit(1);
        }
        run_batch(&args[2]);
    } else if args[1] == "--csv" {
        println!("name,vertices,edges,cliques,ratio,max_clique,min_clique,avg_clique");
        for col_path in &args[2..] {
            analyze_csv(col_path);
        }
    } else {
        analyze_single(&args[1]);
    }
}

fn run_batch(list_file: &str) {
    let content = fs::read_to_string(list_file).expect("Failed to read list file");

    println!("name,vertices,edges,cliques,ratio,max_clique,min_clique,avg_clique");

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        analyze_csv(line);
    }
}

fn analyze_csv(col_path: &str) {
    let col_content = match fs::read_to_string(col_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("# Error reading {}: {}", col_path, e);
            return;
        }
    };

    let (n, edges) = match parse_col_file(&col_content) {
        Some(r) => r,
        None => {
            eprintln!("# Error parsing {}", col_path);
            return;
        }
    };

    let m = edges.len();
    let mut clique_graph = CliqueGraph::new(n);
    for (u, v) in &edges {
        clique_graph.add_edge(*u, *v);
    }
    let cliques = find_balanced_clique_cover(&clique_graph);

    let num_cliques = cliques.len();
    let clique_sizes: Vec<usize> = cliques.iter().map(|c| c.len()).collect();
    let max_clique = *clique_sizes.iter().max().unwrap_or(&0);
    let min_clique = *clique_sizes.iter().min().unwrap_or(&0);
    let avg_clique = clique_sizes.iter().sum::<usize>() as f64 / cliques.len().max(1) as f64;
    let ratio = n as f64 / num_cliques.max(1) as f64;

    let name = std::path::Path::new(col_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown");

    println!(
        "{},{},{},{},{:.2},{},{},{:.2}",
        name, n, m, num_cliques, ratio, max_clique, min_clique, avg_clique
    );
}

fn analyze_single(col_path: &str) {
    let col_content = fs::read_to_string(col_path).expect("Failed to read col file");
    let (n, edges) = parse_col_file(&col_content).expect("Failed to parse .col file");
    let m = edges.len();

    println!("=== Graph Analysis ===");
    println!("File: {}", col_path);
    println!("Vertices: {}", n);
    println!("Edges: {}", m);
    println!();

    let mut clique_graph = CliqueGraph::new(n);
    for (u, v) in &edges {
        clique_graph.add_edge(*u, *v);
    }
    let cliques = find_balanced_clique_cover(&clique_graph);

    println!("=== Balanced Clique Partition ===");
    println!("Number of cliques: {}", cliques.len());
    println!(
        "Vertex-to-clique ratio: {:.2}",
        n as f64 / cliques.len().max(1) as f64
    );

    let clique_sizes: Vec<usize> = cliques.iter().map(|c| c.len()).collect();
    println!(
        "Clique sizes: min={}, max={}, avg={:.2}",
        clique_sizes.iter().min().unwrap_or(&0),
        clique_sizes.iter().max().unwrap_or(&0),
        clique_sizes.iter().sum::<usize>() as f64 / cliques.len().max(1) as f64
    );
}
