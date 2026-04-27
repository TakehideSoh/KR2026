// FullSolverV3 module for ISRP - Uses CaDiCaL 3.0.0
// Based on full_solver.rs but uses cadical-sys-v3 directly
//
// CaDiCaL 3.0.0 features:
// - Improved factor (BVE) enabled by default
// - New variable declaration API for incremental solving

use crate::ISRP;
use cadical_sys_v3::{CaDiCal, Status};
use clique_partition::{find_balanced_clique_cover, Graph as CliqueGraph};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// Sort order for hint constraint literals
#[derive(Clone, Debug, PartialEq)]
pub enum HintSortOrder {
    None,       // Original (non-deterministic) order
    ByVar,      // Sort by variable ID (deterministic)
    ByDegree,   // Sort by vertex degree (ascending)
    ByDegreeDesc, // Sort by vertex degree (descending)
}

/// Simple wrapper around CaDiCaL 3.0.0 for SAT solving
struct CaDiCaL3Solver {
    solver: CaDiCal,
    max_var: i32,
}

impl CaDiCaL3Solver {
    fn new() -> Self {
        Self::with_config(None)
    }

    fn with_config(config: Option<&str>) -> Self {
        let mut solver = CaDiCal::new();
        // CaDiCaL 3.0.0: Apply configuration if specified
        // Available: "default", "plain", "sat", "unsat"
        if let Some(cfg) = config {
            solver.configure(cfg.to_string());
        }
        // Use declare_one_more_variable() to avoid collision with extension variables
        CaDiCaL3Solver {
            solver,
            max_var: 0,
        }
    }

    /// Get a new variable ID from CaDiCaL (avoids collision with extension variables)
    fn new_var(&mut self) -> i32 {
        let var = self.solver.declare_one_more_variable();
        if var > self.max_var {
            self.max_var = var;
        }
        var
    }

    fn add_clause(&mut self, lits: &[i32]) {
        for &lit in lits {
            self.solver.add(lit);
        }
        self.solver.add(0); // terminate clause
    }

    fn solve_with_assumptions(&mut self, assumptions: &[i32]) -> bool {
        for &lit in assumptions {
            self.solver.assume(lit);
        }
        matches!(self.solver.solve(), Status::SATISFIABLE)
    }

    fn model(&mut self, lit: i32) -> i32 {
        self.solver.val(lit)
    }

    fn version() -> String {
        CaDiCal::version()
    }
}

/// Configuration for ablation study features
#[derive(Clone, Debug)]
pub struct AblationConfig {
    pub use_clique: bool,
    pub use_d1: bool,
    pub use_d2: bool,
    pub use_d3: bool,          // Use hint_common (common tokens hint)
    pub use_d4: bool,          // Use hint_common_stay (common tokens stay hint)
    pub use_a: bool,           // Use common token fix assumption (fix start∩goal tokens when k==lower_bound)
    pub use_b: bool,           // Use k=d implication constraints (goal\start: v_i → v_{i+1}, start\goal: ¬v_i → ¬v_{i+1})
    pub use_oc: bool,          // Use once constraints as hints (goal\start: v_i → v_{i+1}, start\goal: ¬v_i → ¬v_{i+1})
    pub hint_sort: HintSortOrder,
}

impl AblationConfig {
    pub fn full() -> Self {
        AblationConfig {
            use_clique: true,
            use_d1: true,
            use_d2: true,
            use_d3: false,
            use_d4: false,
            use_a: true,    // Enabled by default in f
            use_b: true,    // Enabled by default in f
            use_oc: false,
            hint_sort: HintSortOrder::ByDegreeDesc,
        }
    }

    pub fn basic() -> Self {
        AblationConfig {
            use_clique: false,
            use_d1: false,
            use_d2: false,
            use_d3: false,
            use_d4: false,
            use_a: false,
            use_b: false,
            use_oc: false,
            hint_sort: HintSortOrder::None,
        }
    }

    pub fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if s.is_empty() {
            return Err("Empty option string".to_string());
        }

        let (mut config, rest) = if s.starts_with('f') || s.starts_with('F') {
            (Self::full(), &s[1..])
        } else if s.starts_with('b') || s.starts_with('B') {
            (Self::basic(), &s[1..])
        } else {
            return Err(format!("Option must start with 'f' (full) or 'b' (basic): {}", s));
        };

        let mut i = 0;
        let chars: Vec<char> = rest.chars().collect();
        while i < chars.len() {
            let sign = chars[i];
            if sign != '+' && sign != '-' {
                return Err(format!("Expected '+' or '-' at position {}: {}", i, rest));
            }
            i += 1;

            let start = i;
            while i < chars.len() && chars[i] != '+' && chars[i] != '-' {
                i += 1;
            }
            let feature: String = chars[start..i].iter().collect();
            let feature = feature.to_lowercase();

            let enable = sign == '+';
            match feature.as_str() {
                "clique" | "c" => config.use_clique = enable,
                "d1" => config.use_d1 = enable,
                "d2" => config.use_d2 = enable,
                "d3" => config.use_d3 = enable,
                "d4" => config.use_d4 = enable,
                "a" => config.use_a = enable,
                "b" => config.use_b = enable,
                "oc" => config.use_oc = enable,
                "sort_var" | "sv" => {
                    config.hint_sort = if enable { HintSortOrder::ByVar } else { HintSortOrder::None };
                }
                "sort_deg" | "sd" => {
                    config.hint_sort = if enable { HintSortOrder::ByDegree } else { HintSortOrder::None };
                }
                "sort_deg_desc" | "sdd" => {
                    config.hint_sort = if enable { HintSortOrder::ByDegreeDesc } else { HintSortOrder::None };
                }
                "" => return Err(format!("Empty feature name after '{}'", sign)),
                _ => return Err(format!("Unknown feature: {}", feature)),
            }
        }

        Ok(config)
    }

    pub fn description(&self) -> String {
        let mut parts = Vec::new();
        if self.use_clique {
            parts.push("clique");
        }
        if self.use_d1 {
            parts.push("d1");
        }
        if self.use_d2 {
            parts.push("d2");
        }
        if self.use_d3 {
            parts.push("d3");
        }
        if self.use_d4 {
            parts.push("d4");
        }
        if self.use_a {
            parts.push("a");
        }
        if self.use_b {
            parts.push("b");
        }
        if self.use_oc {
            parts.push("oc");
        }
        match self.hint_sort {
            HintSortOrder::None => {}
            HintSortOrder::ByVar => parts.push("sort_var"),
            HintSortOrder::ByDegree => parts.push("sort_deg"),
            HintSortOrder::ByDegreeDesc => parts.push("sort_deg_desc"),
        }
        if parts.is_empty() {
            "basic".to_string()
        } else {
            parts.join("+")
        }
    }
}

/// Logger with elapsed time from start
pub struct Logger {
    start: Instant,
    verbose: bool,
}

impl Logger {
    pub fn new(verbose: bool) -> Self {
        Logger {
            start: Instant::now(),
            verbose,
        }
    }

    pub fn with_start(start: Instant, verbose: bool) -> Self {
        Logger { start, verbose }
    }

    pub fn start_time(&self) -> Instant {
        self.start
    }

    pub fn is_verbose(&self) -> bool {
        self.verbose
    }

    pub fn log(&self, msg: &str) {
        if self.verbose {
            let elapsed = self.start.elapsed().as_secs_f64();
            eprintln!("c [{:8.3}] {}", elapsed, msg);
        }
    }
}

pub struct FullSolverV3 {
    solver: CaDiCaL3Solver,

    // Graph data
    vertices: Vec<usize>,
    edges: Vec<(usize, usize)>,
    cliques: Vec<Vec<usize>>,
    degree: HashMap<usize, usize>, // Vertex degree for sorting

    // Problem parameters
    #[allow(dead_code)]
    n: usize,
    tokens: usize,
    init: HashSet<usize>,
    goal: HashSet<usize>,

    // SAT variable management
    dimacs_counter: i32,
    num_clauses: usize,

    // Variable mappings
    node: HashMap<(usize, usize), i32>,
    clique_vars: HashMap<(usize, usize), i32>,
    move10: HashMap<(usize, usize, usize), i32>,
    block_lit: HashMap<usize, i32>,

    // Encoded step tracker
    encoded_step: usize,

    // Step lower bound
    step_lower_bound: usize,

    // Block literal for k=d implication constraints
    keqd_block_lit: Option<i32>,

    // Configuration
    config: AblationConfig,

    logger: Logger,
}

impl FullSolverV3 {
    pub fn new(isrp: &ISRP, config: AblationConfig, verbose: bool) -> Self {
        let n = isrp.graph().node_count();
        let tokens = isrp.k();
        let vertices: Vec<usize> = (1..=n).collect();
        let edges: Vec<(usize, usize)> = isrp.graph().edges().collect();

        // Compute vertex degrees
        let mut degree: HashMap<usize, usize> = HashMap::new();
        for v in 1..=n {
            degree.insert(v, 0);
        }
        for &(u, v) in &edges {
            *degree.entry(u).or_insert(0) += 1;
            *degree.entry(v).or_insert(0) += 1;
        }

        // Compute clique partition only if needed
        let cliques = if config.use_clique {
            Self::compute_clique_partition(isrp)
        } else {
            Vec::new()
        };

        // Compute step lower bound
        let start_only: HashSet<_> = isrp.start().difference(isrp.goal()).collect();
        let goal_only: HashSet<_> = isrp.goal().difference(isrp.start()).collect();
        let step_lower_bound = start_only.len().max(goal_only.len());

        let logger = Logger::new(verbose);
        logger.log(&format!("FullSolverV3 using CaDiCaL {}", CaDiCaL3Solver::version()));
        logger.log(&format!("config: {}", config.description()));
        if config.use_clique {
            logger.log(&format!(
                "clique partition: {} cliques for {} vertices",
                cliques.len(),
                n
            ));
        }
        logger.log(&format!(
            "step lower bound: {} (start_only={}, goal_only={})",
            step_lower_bound,
            start_only.len(),
            goal_only.len()
        ));

        // Check for CADICAL_CONFIG environment variable
        let cadical_config = std::env::var("CADICAL_CONFIG").ok();
        let solver = if let Some(ref cfg) = cadical_config {
            logger.log(&format!("CaDiCaL config: {}", cfg));
            CaDiCaL3Solver::with_config(Some(cfg))
        } else {
            CaDiCaL3Solver::new()
        };

        FullSolverV3 {
            solver,
            vertices,
            edges,
            cliques,
            degree,
            n,
            tokens,
            init: isrp.start().clone(),
            goal: isrp.goal().clone(),
            dimacs_counter: 1,
            num_clauses: 0,
            node: HashMap::new(),
            clique_vars: HashMap::new(),
            move10: HashMap::new(),
            block_lit: HashMap::new(),
            encoded_step: 0,
            step_lower_bound,
            keqd_block_lit: None,
            config,
            logger,
        }
    }

    fn compute_clique_partition(isrp: &ISRP) -> Vec<Vec<usize>> {
        let n = isrp.graph().node_count();
        let mut clique_graph = CliqueGraph::new(n);

        for (u, v) in isrp.graph().edges() {
            clique_graph.add_edge(u, v);
        }

        find_balanced_clique_cover(&clique_graph)
    }

    fn issue_aux_var(&mut self) -> i32 {
        // Use CaDiCaL's variable allocation to avoid collision with extension variables
        let var = self.solver.new_var();
        self.dimacs_counter = self.dimacs_counter.max(var + 1);
        var
    }

    fn add_clause(&mut self, lits: &[i32]) {
        self.solver.add_clause(lits);
        self.num_clauses += 1;
    }

    fn add_node_var_at_k(&mut self, k: usize) {
        let vertices = self.vertices.clone();
        for v in vertices {
            let lit = self.issue_aux_var();
            self.node.insert((v, k), lit);
        }
    }

    fn add_clique_var_at_k(&mut self, k: usize) {
        let num_cliques = self.cliques.len();
        for i in 0..num_cliques {
            let lit = self.issue_aux_var();
            self.clique_vars.insert((i, k), lit);
        }
    }

    fn add_move10_var(&mut self, i: usize, j: usize) {
        let vertices = self.vertices.clone();
        for v in vertices {
            let lit = self.issue_aux_var();
            self.move10.insert((v, i, j), lit);
        }
    }

    fn def_spot_var(&mut self, start: usize, end: usize) {
        for i in start..=end {
            self.add_node_var_at_k(i);
            if self.config.use_clique {
                self.add_clique_var_at_k(i);
            }
        }
    }

    fn def_step_var(&mut self, start: usize, end: usize) {
        for i in start..=end {
            self.add_move10_var(i - 1, i);
        }
    }

    fn def_spot_constraint(&mut self, start: usize, end: usize) {
        let edges = self.edges.clone();
        for i in start..=end {
            for &(u, v) in &edges {
                let nu = self.node[&(u, i)];
                let nv = self.node[&(v, i)];
                self.add_clause(&[-nu, -nv]);
            }
        }
    }

    fn def_clique_constraint(&mut self, start: usize, end: usize) {
        let cliques = self.cliques.clone();
        for i in start..=end {
            for (ci, clique) in cliques.iter().enumerate() {
                let clique_lit = self.clique_vars[&(ci, i)];

                let mut clause: Vec<i32> = vec![-clique_lit];
                for &v in clique {
                    clause.push(self.node[&(v, i)]);
                }
                self.add_clause(&clause);

                for &v in clique {
                    let vj = self.node[&(v, i)];
                    self.add_clause(&[-vj, clique_lit]);
                }
            }
        }
    }

    fn def_at_most_one_le4(&mut self, lits: &[i32]) {
        for i in 0..lits.len() {
            for j in (i + 1)..lits.len() {
                self.add_clause(&[-lits[i], -lits[j]]);
            }
        }
    }

    fn def_at_most_one(&mut self, lits: &[i32]) {
        if lits.len() <= 4 {
            self.def_at_most_one_le4(lits);
        } else {
            let first3: Vec<i32> = lits.iter().take(3).copied().collect();
            let remains: Vec<i32> = lits.iter().skip(3).copied().collect();
            let y = self.issue_aux_var();

            let mut with_y1: Vec<i32> = vec![y];
            with_y1.extend(&first3);
            self.def_at_most_one(&with_y1);

            let mut with_y2: Vec<i32> = vec![y];
            with_y2.extend(&remains);
            self.def_at_most_one(&with_y2);
        }
    }

    fn sinz(&mut self, lits: &[i32]) {
        let n = lits.len();
        if n <= 2 {
            self.def_at_most_one(lits);
            return;
        }

        let s: HashMap<usize, i32> = (1..n).map(|i| (i, self.issue_aux_var())).collect();

        self.add_clause(&[-lits[0], s[&1]]);
        self.add_clause(&[-lits[n - 1], -s[&(n - 1)]]);

        for i in 2..n {
            self.add_clause(&[-lits[i - 1], s[&i]]);
            self.add_clause(&[-s[&(i - 1)], s[&i]]);
            self.add_clause(&[-lits[i - 1], -s[&(i - 1)]]);
        }
    }

    fn sinz_k(&mut self, lits: &[i32], k: usize, block_lits: &[i32]) {
        let n = lits.len();
        if k == 0 {
            for &lit in lits {
                let mut clause = vec![-lit];
                clause.extend_from_slice(block_lits);
                self.add_clause(&clause);
            }
            return;
        }

        let mut s: HashMap<(usize, usize), i32> = HashMap::new();
        for i in 1..n {
            for j in 1..=k {
                s.insert((i, j), self.issue_aux_var());
            }
        }

        let mut clause = vec![-lits[0], s[&(1, 1)]];
        clause.extend_from_slice(block_lits);
        self.add_clause(&clause);

        for j in 2..=k {
            let mut clause = vec![-s[&(1, j)]];
            clause.extend_from_slice(block_lits);
            self.add_clause(&clause);
        }

        for i in 2..n {
            let mut clause = vec![-lits[i - 1], s[&(i, 1)]];
            clause.extend_from_slice(block_lits);
            self.add_clause(&clause);

            let mut clause = vec![-s[&(i - 1, 1)], s[&(i, 1)]];
            clause.extend_from_slice(block_lits);
            self.add_clause(&clause);

            for j in 2..=k {
                let mut clause = vec![-lits[i - 1], -s[&(i - 1, j - 1)], s[&(i, j)]];
                clause.extend_from_slice(block_lits);
                self.add_clause(&clause);

                let mut clause = vec![-s[&(i - 1, j)], s[&(i, j)]];
                clause.extend_from_slice(block_lits);
                self.add_clause(&clause);
            }

            let mut clause = vec![-lits[i - 1], -s[&(i - 1, k)]];
            clause.extend_from_slice(block_lits);
            self.add_clause(&clause);
        }

        let mut clause = vec![-lits[n - 1], -s[&(n - 1, k)]];
        clause.extend_from_slice(block_lits);
        self.add_clause(&clause);
    }

    fn sinz_k_improvement_totalize(&mut self, lits: &[i32]) -> Vec<i32> {
        if lits.len() == 1 {
            return lits.to_vec();
        }

        let mid = lits.len() / 2;
        let left_lits: Vec<i32> = lits[..mid].to_vec();
        let right_lits: Vec<i32> = lits[mid..].to_vec();

        let left_l = self.sinz_k_improvement_totalize(&left_lits);
        let right_l = self.sinz_k_improvement_totalize(&right_lits);

        let m = left_l.len() + right_l.len();
        let l: Vec<i32> = (0..m).map(|_| self.issue_aux_var()).collect();

        for sigma in 0..=m {
            for i in 0..=left_l.len() {
                for j in 0..=right_l.len() {
                    if i + j == sigma {
                        if sigma == 0 {
                            self.add_clause(&[left_l[i], right_l[j], -l[sigma]]);
                        } else if sigma == m {
                            self.add_clause(&[-left_l[i - 1], -right_l[j - 1], l[sigma - 1]]);
                        } else {
                            if i == 0 {
                                self.add_clause(&[-right_l[j - 1], l[sigma - 1]]);
                            } else if j == 0 {
                                self.add_clause(&[-left_l[i - 1], l[sigma - 1]]);
                            } else {
                                self.add_clause(&[-left_l[i - 1], -right_l[j - 1], l[sigma - 1]]);
                            }
                            if i == left_l.len() {
                                self.add_clause(&[right_l[j], -l[sigma]]);
                            } else if j == right_l.len() {
                                self.add_clause(&[left_l[i], -l[sigma]]);
                            } else {
                                self.add_clause(&[left_l[i], right_l[j], -l[sigma]]);
                            }
                        }
                    }
                }
            }
        }

        l
    }

    fn sinz_k_improvement(&mut self, lits: &[i32], k: usize) {
        let n = lits.len();
        let s = self.sinz_k_improvement_totalize(lits);

        for i in 0..n {
            if i < k {
                self.add_clause(&[s[i]]);
            } else {
                self.add_clause(&[-s[i]]);
            }
        }
    }

    fn exact_one(&mut self, lits: &[i32]) {
        self.add_clause(lits);
        self.sinz(lits);
    }

    fn exact_k_new(&mut self, lits: &[i32], k: usize) {
        self.add_clause(lits);
        self.sinz_k_improvement(lits, k);
    }

    fn exact_k_nodes(&mut self, step: usize) {
        let node_lits: Vec<i32> = self.vertices.iter().map(|&v| self.node[&(v, step)]).collect();
        self.add_clause(&node_lits);
        self.sinz_k_improvement(&node_lits, self.tokens);
    }

    fn def_step_constraint(&mut self, start: usize, end: usize) {
        let vertices = self.vertices.clone();
        let cliques_len = self.cliques.len();
        let tokens = self.tokens;

        for i in start..=end {
            for &u in &vertices {
                let node_prev = self.node[&(u, i - 1)];
                let node_curr = self.node[&(u, i)];
                let m10 = self.move10[&(u, i - 1, i)];

                self.add_clause(&[-node_prev, node_curr, m10]);
                self.add_clause(&[node_prev, -m10]);
                self.add_clause(&[-node_curr, -m10]);

                if i > 1 {
                    let m10_prev = self.move10[&(u, i - 2, i - 1)];
                    self.add_clause(&[-m10_prev, -m10]);
                }
            }

            let move10_lits: Vec<i32> = vertices
                .iter()
                .map(|&v| self.move10[&(v, i - 1, i)])
                .collect();
            self.exact_one(&move10_lits);

            if self.config.use_clique {
                let clique_lits: Vec<i32> = (0..cliques_len)
                    .map(|ci| self.clique_vars[&(ci, i)])
                    .collect();
                self.exact_k_new(&clique_lits, tokens);
            } else {
                self.exact_k_nodes(i);
            }
        }
    }

    fn base_csp(&mut self, k: usize) {
        if k == 0 {
            self.def_spot_var(0, 0);
            self.def_spot_constraint(0, 0);
            if self.config.use_clique {
                self.def_clique_constraint(0, 0);
            }
            self.encoded_step = 0;
        } else {
            let start = self.encoded_step + 1;
            self.def_spot_var(start, k);
            self.def_step_var(start, k);
            self.def_spot_constraint(start, k);
            if self.config.use_clique {
                self.def_clique_constraint(start, k);
            }
            self.def_step_constraint(start, k);
            self.encoded_step = k;
        }
    }

    fn init_csp(&mut self) {
        let init = self.init.clone();
        let vertices = self.vertices.clone();

        for &v in &vertices {
            let node_v = self.node[&(v, 0)];
            if init.contains(&v) {
                self.add_clause(&[node_v]);
            } else {
                self.add_clause(&[-node_v]);
            }
        }
    }

    fn goal_csp(&mut self, k: usize) {
        let block = self.issue_aux_var();
        self.block_lit.insert(k, block);

        let goal = self.goal.clone();
        let vertices = self.vertices.clone();

        for &v in &vertices {
            let node_v = self.node[&(v, k)];
            if goal.contains(&v) {
                self.add_clause(&[-block, node_v]);
            } else {
                self.add_clause(&[-block, -node_v]);
            }
        }
    }

    /// Sort hint literals based on configuration
    fn sort_hint_lits(&self, ps: &mut Vec<(usize, i32)>) {
        match self.config.hint_sort {
            HintSortOrder::None => {}
            HintSortOrder::ByVar => ps.sort_by_key(|(_, lit)| lit.abs()),
            HintSortOrder::ByDegree => ps.sort_by_key(|(v, _)| self.degree[v]),
            HintSortOrder::ByDegreeDesc => ps.sort_by_key(|(v, _)| std::cmp::Reverse(self.degree[v])),
        }
    }

    fn hint_goal(&mut self, k: usize) {
        let nof_tokens = self.goal.len();
        let goal = self.goal.clone();
        let block = self.block_lit[&k];

        let min_i = if k > nof_tokens + 1 {
            k - nof_tokens - 1
        } else {
            0
        };
        let max_i = if k > 0 { k - 1 } else { 0 };

        for i in min_i..=max_i {
            let mut ps: Vec<(usize, i32)> = goal.iter()
                .map(|&v| (v, -self.node[&(v, i)]))
                .collect();
            self.sort_hint_lits(&mut ps);
            let ps: Vec<i32> = ps.into_iter().map(|(_, lit)| lit).collect();
            self.sinz_k(&ps, k - i, &[-block]);
        }
    }

    fn hint_start(&mut self, k: usize) {
        let nof_tokens = self.init.len();
        let init = self.init.clone();
        let block = self.block_lit[&k];

        let max_i = k.min(nof_tokens + 1);

        for i in 1..=max_i {
            let mut ps: Vec<(usize, i32)> = init.iter()
                .map(|&v| (v, -self.node[&(v, i)]))
                .collect();
            self.sort_hint_lits(&mut ps);
            let ps: Vec<i32> = ps.into_iter().map(|(_, lit)| lit).collect();
            self.sinz_k(&ps, i, &[-block]);
        }
    }

    /// Common tokens hint constraint (d3)
    /// Limits how many tokens from (start ∩ goal) can be absent during transition
    fn hint_common(&mut self, k: usize) {
        let d = self.step_lower_bound;

        // Only apply for d <= k <= d + 10
        if k < d || k > d + 10 {
            return;
        }

        let n = k - d;
        let block = self.block_lit[&k];

        // Get common tokens (start ∩ goal)
        let common: Vec<usize> = self.init.intersection(&self.goal).copied().collect();

        if common.is_empty() || n >= common.len() {
            return; // Constraint always satisfied
        }

        let mut aux_lits: Vec<i32> = Vec::new();

        for &v in &common {
            let aux = self.issue_aux_var();
            aux_lits.push(aux);

            // ∧_{s ∈ d..k} (¬node[v,s] → aux)
            // = ∧_{s ∈ d..k} (node[v,s] ∨ aux)
            for s in d..=k {
                let node_v = self.node[&(v, s)];
                self.add_clause(&[node_v, aux]);
            }
        }

        // block OR (∑ aux_vi <= n)
        self.sinz_k(&aux_lits, n, &[-block]);
    }

    /// Common tokens stay constraint (d4)
    /// Promotes keeping tokens from (start ∩ goal) occupied for all steps in d..k
    fn hint_common_stay(&mut self, k: usize) {
        let d = self.step_lower_bound;

        // Only apply for d <= k <= d + 10
        if k < d || k > d + 10 {
            return;
        }

        let n = k - d;
        let block = self.block_lit[&k];

        // Get common tokens (start ∩ goal)
        let common: Vec<usize> = self.init.intersection(&self.goal).copied().collect();

        if common.is_empty() || n >= common.len() {
            return; // Constraint always satisfied
        }

        let mut aux_lits: Vec<i32> = Vec::new();

        for &v in &common {
            let aux = self.issue_aux_var();
            aux_lits.push(aux);

            // aux -> ∧_{s ∈ d..k} node[v,s]
            // = ∧_{s ∈ d..k} (¬aux ∨ node[v,s])
            for s in d..=k {
                let node_v = self.node[&(v, s)];
                self.add_clause(&[-aux, node_v]);
            }
        }

        // block OR (∑ aux_vi >= |common| - n)
        // Equivalent to: block OR (∑ ¬aux_vi <= n)
        let neg_aux: Vec<i32> = aux_lits.iter().map(|&lit| -lit).collect();
        self.sinz_k(&neg_aux, n, &[-block]);
    }

    /// Once constraints (oc): monotonicity constraints without block_lit
    /// - For v ∈ goal \ start: v_i → v_{i+1} (once token arrives at goal-only vertex, it stays)
    /// - For v ∈ start \ goal: ¬v_i → ¬v_{i+1} (once token leaves start-only vertex, it doesn't return)
    fn once_constraints(&mut self, k: usize) {
        // goal \ start: once a token arrives, it stays
        let goal_only: Vec<usize> = self.goal.difference(&self.init).copied().collect();
        for &v in &goal_only {
            // v_{k-1} → v_k is ¬v_{k-1} ∨ v_k
            let vk1 = self.node[&(v, k - 1)];
            let vk = self.node[&(v, k)];
            self.add_clause(&[-vk1, vk]);
        }

        // start \ goal: once a token leaves, it doesn't return
        // let start_only: Vec<usize> = self.init.difference(&self.goal).copied().collect();
        // for &v in &start_only {
        //     // ¬v_{k-1} → ¬v_k is v_{k-1} ∨ ¬v_k
        //     let vk1 = self.node[&(v, k - 1)];
        //     let vk = self.node[&(v, k)];
        //     self.add_clause(&[vk1, -vk]);
        // }
    }

    fn extract_path(&mut self, k: usize) -> Vec<Vec<usize>> {
        let mut path = Vec::new();

        for i in 0..=k {
            let mut state = Vec::new();
            for &v in &self.vertices.clone() {
                let lit = self.node[&(v, i)];
                if self.solver.model(lit) > 0 {
                    state.push(v);
                }
            }
            state.sort();
            path.push(state);
        }

        path
    }

    pub fn solve(&mut self, max_steps: usize) -> Option<(usize, Vec<Vec<usize>>)> {
        self.base_csp(0);
        self.init_csp();

        let start_step = self.step_lower_bound.max(1);
        self.logger.log(&format!(
            "starting from step {} (lower bound: {})",
            start_step, self.step_lower_bound
        ));

        for k in start_step..=max_steps {
            let t0 = Instant::now();

            self.base_csp(k);
            self.goal_csp(k);

            if self.config.use_d1 {
                self.hint_start(k);
            }
            if self.config.use_d2 {
                self.hint_goal(k);
            }
            if self.config.use_d3 {
                self.hint_common(k);
            }
            if self.config.use_d4 {
                self.hint_common_stay(k);
            }
            if self.config.use_oc {
                self.once_constraints(k);
            }

            let t1 = Instant::now();
            let time_encode = t1.duration_since(t0);

            let mut assumptions: Vec<i32> = (start_step..=k)
                .map(|i| {
                    let bl = self.block_lit[&i];
                    if i < k {
                        -bl
                    } else {
                        bl
                    }
                })
                .collect();

            // When k == step_lower_bound and use_a is enabled,
            // 1. fix common tokens (start ∩ goal) in place for all steps
            // 2. fix vertices not in (start ∪ goal) to be always empty
            if self.config.use_a && k == self.step_lower_bound {
                let common: Vec<usize> = self.init.intersection(&self.goal).copied().collect();
                for &v in &common {
                    for s in 1..=k {
                        assumptions.push(self.node[&(v, s)]);
                    }
                }

                // Vertices not in start ∪ goal should never have a token
                let start_or_goal: std::collections::HashSet<usize> =
                    self.init.union(&self.goal).copied().collect();
                let outside: Vec<usize> = self.vertices.iter()
                    .filter(|v| !start_or_goal.contains(v))
                    .copied()
                    .collect();
                for &v in &outside {
                    for s in 0..=k {
                        assumptions.push(-self.node[&(v, s)]);
                    }
                }

                self.logger.log(&format!(
                    "use_a: common={} outside={} steps={} ({} assumptions)",
                    common.len(),
                    outside.len(),
                    k,
                    common.len() * k + outside.len() * (k + 1)
                ));
            }

            // When use_b is enabled, add implication constraints for k == step_lower_bound:
            // - For v ∈ goal \ start: v_i → v_{i+1} (once token arrives at goal-only vertex, it stays)
            // - For v ∈ start \ goal: ¬v_i → ¬v_{i+1} (once token leaves start-only vertex, it doesn't return)
            // For k > step_lower_bound, deactivate these constraints with -block_b
            if self.config.use_b {
                if k == self.step_lower_bound {
                    // Create block_lit for k=d constraints if not already created
                    if self.keqd_block_lit.is_none() {
                        self.keqd_block_lit = Some(self.issue_aux_var());
                    }
                    let block_b = self.keqd_block_lit.unwrap();

                    // goal \ start: once a token arrives, it stays
                    let goal_only: Vec<usize> = self.goal.difference(&self.init).copied().collect();
                    for &v in &goal_only {
                        for i in 0..k {
                            // v_i → v_{i+1} is ¬v_i ∨ v_{i+1}
                            // With block_lit: [-block_b, -node[v,i], node[v,i+1]]
                            let vi = self.node[&(v, i)];
                            let vi1 = self.node[&(v, i + 1)];
                            self.add_clause(&[-block_b, -vi, vi1]);
                        }
                    }

                    // start \ goal: once a token leaves, it doesn't return
                    let start_only: Vec<usize> = self.init.difference(&self.goal).copied().collect();
                    for &v in &start_only {
                        for i in 0..k {
                            // ¬v_i → ¬v_{i+1} is v_i ∨ ¬v_{i+1}
                            // With block_lit: [-block_b, node[v,i], -node[v,i+1]]
                            let vi = self.node[&(v, i)];
                            let vi1 = self.node[&(v, i + 1)];
                            self.add_clause(&[-block_b, vi, -vi1]);
                        }
                    }

                    // Add block_b to assumptions to activate these constraints
                    assumptions.push(block_b);

                    self.logger.log(&format!(
                        "use_b: goal_only={} start_only={} steps={} ({} clauses)",
                        goal_only.len(),
                        start_only.len(),
                        k,
                        (goal_only.len() + start_only.len()) * k
                    ));
                } else if k == self.step_lower_bound + 1 {
                    // First step after lower bound: add unit clause to permanently deactivate +b
                    if let Some(block_b) = self.keqd_block_lit {
                        self.add_clause(&[-block_b]);
                        self.logger.log("use_b: deactivated with unit clause [-block_b]");
                    }
                }
                // For k > step_lower_bound + 1, nothing needed (already deactivated by unit clause)
            }

            let sat = self.solver.solve_with_assumptions(&assumptions);
            let t2 = Instant::now();
            let time_solve = t2.duration_since(t1);

            self.logger.log(&format!(
                "step={:3}: encode={:.3}s solve={:.3}s total={:.3}s vars={} clauses={} sat={}",
                k,
                time_encode.as_secs_f64(),
                time_solve.as_secs_f64(),
                t2.duration_since(t0).as_secs_f64(),
                self.dimacs_counter,
                self.num_clauses,
                sat
            ));

            if sat {
                let path = self.extract_path(k);
                self.logger.log(&format!("found solution in {} steps", k));
                return Some((k, path));
            } else {
                let block = self.block_lit[&k];
                self.add_clause(&[-block]);
            }
        }

        self.logger
            .log(&format!("no solution found within {} steps", max_steps));
        None
    }

    pub fn bmc_solve(isrp: &ISRP, max_steps: usize) -> Option<(usize, Vec<Vec<usize>>)> {
        Self::bmc_solve_with_config(isrp, max_steps, AblationConfig::full(), false)
    }

    pub fn bmc_solve_verbose(
        isrp: &ISRP,
        max_steps: usize,
        verbose: bool,
    ) -> Option<(usize, Vec<Vec<usize>>)> {
        Self::bmc_solve_with_config(isrp, max_steps, AblationConfig::full(), verbose)
    }

    pub fn bmc_solve_with_config(
        isrp: &ISRP,
        max_steps: usize,
        config: AblationConfig,
        verbose: bool,
    ) -> Option<(usize, Vec<Vec<usize>>)> {
        let mut solver = FullSolverV3::new(isrp, config, verbose);
        solver.solve(max_steps)
    }

    /// Get CaDiCaL version string
    pub fn cadical_version() -> String {
        CaDiCaL3Solver::version()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ISRP;

    fn create_test_isrp() -> ISRP {
        let col = "p 7 7\ne 1 2\ne 1 3\ne 2 7\ne 3 4\ne 3 5\ne 4 6\ne 5 6\n";
        let dat = "s 3 6 7\nt 4 5 7\n";
        ISRP::from_contents(col, dat).unwrap()
    }

    #[test]
    fn test_full_solver_v3_full_config() {
        let isrp = create_test_isrp();
        let result = FullSolverV3::bmc_solve_with_config(&isrp, 10, AblationConfig::full(), false);
        assert!(result.is_some());
    }

    #[test]
    fn test_full_solver_v3_basic_config() {
        let isrp = create_test_isrp();
        let result = FullSolverV3::bmc_solve_with_config(&isrp, 10, AblationConfig::basic(), false);
        assert!(result.is_some());
    }

    #[test]
    #[cfg(feature = "cadical2")]
    fn test_full_solver_v3_matches_full_solver() {
        let isrp = create_test_isrp();

        let result_full = crate::full_solver::FullSolver::bmc_solve_with_config(
            &isrp, 10, crate::full_solver::AblationConfig::full(), false);
        let result_v3 = FullSolverV3::bmc_solve_with_config(
            &isrp, 10, AblationConfig::full(), false);

        assert!(result_full.is_some());
        assert!(result_v3.is_some());
        assert_eq!(result_full.unwrap().0, result_v3.unwrap().0);
    }

    #[test]
    fn test_cadical_version() {
        let version = FullSolverV3::cadical_version();
        assert!(version.starts_with("3."));
    }
}
