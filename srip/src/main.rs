// SRIP - SAT-based Reconfiguration of Independent set Problem solver

use srip::ISRP;
use std::env;
use std::fs;
use std::process;

use srip::full_solver_v3::{FullSolverV3, AblationConfig};
use srip::full_solver_v4::FullSolverV4;

fn print_usage(program: &str) {
    eprintln!("Usage: {} [options] <col_file> <dat_file>", program);
    eprintln!();
    eprintln!("Options:");
    eprintln!("  -s, --solver <solver>     Solver to use: v3, v4 (default: v3)");
    eprintln!("                            v3: full_solver_v3 (CaDiCaL 3.0.0)");
    eprintln!("                            v4: full_solver_v4 (v3 + hard clauses at lower bound)");
    eprintln!("  -op, --ablation <spec>    Ablation config for full_solver (default: f)");
    eprintln!("                            Format: (f|b)[+/-feature]...");
    eprintln!("                            f=full, b=basic, features: clique, d1, d2");
    eprintln!("                            Examples: f, b, b+d1+d2, f-d1, f-d2, b+clique");
    eprintln!("  -m, --max-steps <n>       Maximum BMC steps (default: unlimited)");
    eprintln!("  -v, --verbose             Verbose output");
    eprintln!("  -h, --help                Show this help");
    eprintln!();
    eprintln!("Arguments:");
    eprintln!("  col_file                  Graph file in DIMACS format");
    eprintln!("  dat_file                  Start/goal sets file");
}

#[derive(Clone, Copy, PartialEq)]
enum SolverType {
    FullSolverV3,
    FullSolverV4,
}

struct Config {
    col_path: String,
    dat_path: String,
    solver: SolverType,
    max_steps: usize,
    verbose: bool,
    ablation_spec: Option<String>,
}

fn parse_args() -> Result<Config, String> {
    let args: Vec<String> = env::args().collect();

    let mut solver = SolverType::FullSolverV3;
    let mut max_steps: usize = usize::MAX;
    let mut verbose = false;
    let mut positional: Vec<String> = Vec::new();
    let mut ablation_spec: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage(&args[0]);
                process::exit(0);
            }
            "-s" | "--solver" => {
                i += 1;
                if i >= args.len() {
                    return Err("Missing argument for --solver".to_string());
                }
                solver = match args[i].as_str() {
                    "full_solver_v3" | "fullv3" | "v3" | "full" => SolverType::FullSolverV3,
                    "full_solver_v4" | "fullv4" | "v4" => SolverType::FullSolverV4,
                    s => return Err(format!("Unknown solver: {}", s)),
                };
            }
            "-m" | "--max-steps" => {
                i += 1;
                if i >= args.len() {
                    return Err("Missing argument for --max-steps".to_string());
                }
                max_steps = args[i].parse().map_err(|_| "Invalid max-steps value")?;
            }
            "-v" | "--verbose" => {
                verbose = true;
            }
            "-op" | "--ablation" => {
                i += 1;
                if i >= args.len() {
                    return Err("Missing argument for --ablation".to_string());
                }
                ablation_spec = Some(args[i].clone());
            }
            s if s.starts_with("-op:") => {
                let spec = &s[4..];
                ablation_spec = Some(spec.to_string());
            }
            s if s.starts_with('-') => {
                return Err(format!("Unknown option: {}", s));
            }
            _ => {
                positional.push(arg.clone());
            }
        }
        i += 1;
    }

    if positional.len() < 2 {
        return Err("Missing required arguments: col_file and dat_file".to_string());
    }

    Ok(Config {
        col_path: positional[0].clone(),
        dat_path: positional[1].clone(),
        solver,
        max_steps,
        verbose,
        ablation_spec,
    })
}

fn main() {
    let config = parse_args().unwrap_or_else(|e| {
        eprintln!("Error: {}", e);
        eprintln!();
        print_usage(&env::args().next().unwrap_or_else(|| "srip".to_string()));
        process::exit(1);
    });

    // Read input files
    let col_content = fs::read_to_string(&config.col_path).unwrap_or_else(|e| {
        eprintln!("Error reading {}: {}", config.col_path, e);
        process::exit(1);
    });

    let dat_content = fs::read_to_string(&config.dat_path).unwrap_or_else(|e| {
        eprintln!("Error reading {}: {}", config.dat_path, e);
        process::exit(1);
    });

    // Parse ISRP instance
    let isrp = ISRP::from_contents(&col_content, &dat_content).unwrap_or_else(|e| {
        eprintln!("Error parsing input: {}", e);
        process::exit(1);
    });

    let cfg = config.ablation_spec.as_ref()
        .map(|s| AblationConfig::from_str(s).unwrap_or_else(|_| AblationConfig::full()))
        .unwrap_or_else(AblationConfig::full);

    let solver_desc = match config.solver {
        SolverType::FullSolverV3 => format!("full_solver_v3({})", cfg.description()),
        SolverType::FullSolverV4 => format!("full_solver_v4({})", cfg.description()),
    };

    eprintln!(
        "c SRIP v1.0 - n={}, k={}, max_steps={}, solver={}",
        isrp.graph().node_count(),
        isrp.k(),
        config.max_steps,
        solver_desc
    );

    // Solve
    let result = match config.solver {
        SolverType::FullSolverV3 => FullSolverV3::bmc_solve_with_config(&isrp, config.max_steps, cfg, config.verbose),
        SolverType::FullSolverV4 => FullSolverV4::bmc_solve_with_config(&isrp, config.max_steps, cfg, config.verbose),
    };

    match result {
        Some((steps, path)) => {
            println!("s SATISFIABLE");
            println!("c steps={}", steps);
            for (t, state) in path.iter().enumerate() {
                let state_str: Vec<String> = state.iter().map(|v| v.to_string()).collect();
                println!("v {} {}", t, state_str.join(" "));
            }
        }
        None => {
            println!("s UNKNOWN");
            eprintln!("c No solution found within {} steps", config.max_steps);
        }
    }
}
