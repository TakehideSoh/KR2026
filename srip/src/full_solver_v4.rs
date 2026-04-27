// FullSolverV4 module for ISRP - Uses CaDiCaL 3.0.0
// Based on full_solver_v3.rs
//
// Key difference from V3:
// - At k == step_lower_bound: adds +a and +b constraints as hard clauses (not assumptions)
// - If UNSAT at step_lower_bound, creates a fresh solver for k > step_lower_bound without +b

use crate::ISRP;
use crate::full_solver_v3::{AblationConfig, HintSortOrder, Logger};
use cadical_sys_v3::{CaDiCal, Status};
use clique_partition::{find_balanced_clique_cover, Graph as CliqueGraph};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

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
        if let Some(cfg) = config {
            solver.configure(cfg.to_string());
        }
        CaDiCaL3Solver {
            solver,
            max_var: 0,
        }
    }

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
        self.solver.add(0);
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

pub struct FullSolverV4 {
    solver: CaDiCaL3Solver,
    vertices: Vec<usize>,
    edges: Vec<(usize, usize)>,
    cliques: Vec<Vec<usize>>,
    degree: HashMap<usize, usize>,
    #[allow(dead_code)]
    n: usize,
    tokens: usize,
    init: HashSet<usize>,
    goal: HashSet<usize>,
    dimacs_counter: i32,
    num_clauses: usize,
    node: HashMap<(usize, usize), i32>,
    clique_vars: HashMap<(usize, usize), i32>,
    move10: HashMap<(usize, usize, usize), i32>,
    block_lit: HashMap<usize, i32>,
    encoded_step: usize,
    step_lower_bound: usize,
    config: AblationConfig,
    logger: Logger,
}

impl FullSolverV4 {
    pub fn new(isrp: &ISRP, config: AblationConfig, verbose: bool, logger: Option<Logger>) -> Self {
        let n = isrp.graph().node_count();
        let tokens = isrp.k();
        let vertices: Vec<usize> = (1..=n).collect();
        let edges: Vec<(usize, usize)> = isrp.graph().edges().collect();

        let mut degree: HashMap<usize, usize> = HashMap::new();
        for v in 1..=n {
            degree.insert(v, 0);
        }
        for &(u, v) in &edges {
            *degree.entry(u).or_insert(0) += 1;
            *degree.entry(v).or_insert(0) += 1;
        }

        let cliques = if config.use_clique {
            Self::compute_clique_partition(isrp)
        } else {
            Vec::new()
        };

        let start_only: HashSet<_> = isrp.start().difference(isrp.goal()).collect();
        let goal_only: HashSet<_> = isrp.goal().difference(isrp.start()).collect();
        let step_lower_bound = start_only.len().max(goal_only.len());

        let logger = logger.unwrap_or_else(|| Logger::new(verbose));

        let cadical_config = std::env::var("CADICAL_CONFIG").ok();
        let solver = if let Some(ref cfg) = cadical_config {
            CaDiCaL3Solver::with_config(Some(cfg))
        } else {
            CaDiCaL3Solver::new()
        };

        FullSolverV4 {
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
        let var = self.solver.new_var();
        self.dimacs_counter = self.dimacs_counter.max(var + 1);
        var
    }

    fn add_clause(&mut self, lits: &[i32]) {
        self.solver.add_clause(lits);
        self.num_clauses += 1;
    }

    fn add_node_var_at_k(&mut self, k: usize) {
        for v in self.vertices.clone() {
            let lit = self.issue_aux_var();
            self.node.insert((v, k), lit);
        }
    }

    fn add_clique_var_at_k(&mut self, k: usize) {
        for i in 0..self.cliques.len() {
            let lit = self.issue_aux_var();
            self.clique_vars.insert((i, k), lit);
        }
    }

    fn add_move10_var(&mut self, i: usize, j: usize) {
        for v in self.vertices.clone() {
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
        let left_l = self.sinz_k_improvement_totalize(&lits[..mid].to_vec());
        let right_l = self.sinz_k_improvement_totalize(&lits[mid..].to_vec());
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
            let move10_lits: Vec<i32> = vertices.iter().map(|&v| self.move10[&(v, i - 1, i)]).collect();
            self.exact_one(&move10_lits);
            if self.config.use_clique {
                let clique_lits: Vec<i32> = (0..cliques_len).map(|ci| self.clique_vars[&(ci, i)]).collect();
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
        let min_i = if k > nof_tokens + 1 { k - nof_tokens - 1 } else { 0 };
        let max_i = if k > 0 { k - 1 } else { 0 };
        for i in min_i..=max_i {
            let mut ps: Vec<(usize, i32)> = goal.iter().map(|&v| (v, -self.node[&(v, i)])).collect();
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
            let mut ps: Vec<(usize, i32)> = init.iter().map(|&v| (v, -self.node[&(v, i)])).collect();
            self.sort_hint_lits(&mut ps);
            let ps: Vec<i32> = ps.into_iter().map(|(_, lit)| lit).collect();
            self.sinz_k(&ps, i, &[-block]);
        }
    }

    fn hint_common(&mut self, k: usize) {
        let d = self.step_lower_bound;
        if k < d || k > d + 10 { return; }
        let n = k - d;
        let block = self.block_lit[&k];
        let common: Vec<usize> = self.init.intersection(&self.goal).copied().collect();
        if common.is_empty() || n >= common.len() { return; }
        let mut aux_lits: Vec<i32> = Vec::new();
        for &v in &common {
            let aux = self.issue_aux_var();
            aux_lits.push(aux);
            for s in d..=k {
                let node_v = self.node[&(v, s)];
                self.add_clause(&[node_v, aux]);
            }
        }
        self.sinz_k(&aux_lits, n, &[-block]);
    }

    fn hint_common_stay(&mut self, k: usize) {
        let d = self.step_lower_bound;
        if k < d || k > d + 10 { return; }
        let n = k - d;
        let block = self.block_lit[&k];
        let common: Vec<usize> = self.init.intersection(&self.goal).copied().collect();
        if common.is_empty() || n >= common.len() { return; }
        let mut aux_lits: Vec<i32> = Vec::new();
        for &v in &common {
            let aux = self.issue_aux_var();
            aux_lits.push(aux);
            for s in d..=k {
                let node_v = self.node[&(v, s)];
                self.add_clause(&[-aux, node_v]);
            }
        }
        let neg_aux: Vec<i32> = aux_lits.iter().map(|&lit| -lit).collect();
        self.sinz_k(&neg_aux, n, &[-block]);
    }

    fn once_constraints(&mut self, k: usize) {
        let goal_only: Vec<usize> = self.goal.difference(&self.init).copied().collect();
        for &v in &goal_only {
            let vk1 = self.node[&(v, k - 1)];
            let vk = self.node[&(v, k)];
            self.add_clause(&[-vk1, vk]);
        }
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

    /// Add +a constraints as hard clauses (not assumptions)
    fn add_a_clauses(&mut self, k: usize) {
        // Fix common tokens (start ∩ goal) in place for all steps
        let common: Vec<usize> = self.init.intersection(&self.goal).copied().collect();
        for &v in &common {
            for s in 1..=k {
                self.add_clause(&[self.node[&(v, s)]]);
            }
        }

        // Fix vertices not in (start ∪ goal) to be always empty
        let start_or_goal: HashSet<usize> = self.init.union(&self.goal).copied().collect();
        let outside: Vec<usize> = self.vertices.iter()
            .filter(|v| !start_or_goal.contains(v))
            .copied()
            .collect();
        for &v in &outside {
            for s in 0..=k {
                self.add_clause(&[-self.node[&(v, s)]]);
            }
        }

        self.logger.log(&format!(
            "add_a_clauses: common={} outside={} steps={} ({} clauses)",
            common.len(),
            outside.len(),
            k,
            common.len() * k + outside.len() * (k + 1)
        ));
    }

    /// Add +b constraints as hard clauses (no block_lit)
    fn add_b_clauses(&mut self, k: usize) {
        // goal \ start: once a token arrives, it stays
        let goal_only: Vec<usize> = self.goal.difference(&self.init).copied().collect();
        for &v in &goal_only {
            for i in 0..k {
                let vi = self.node[&(v, i)];
                let vi1 = self.node[&(v, i + 1)];
                self.add_clause(&[-vi, vi1]);
            }
        }

        // start \ goal: once a token leaves, it doesn't return
        let start_only: Vec<usize> = self.init.difference(&self.goal).copied().collect();
        for &v in &start_only {
            for i in 0..k {
                let vi = self.node[&(v, i)];
                let vi1 = self.node[&(v, i + 1)];
                self.add_clause(&[vi, -vi1]);
            }
        }

        self.logger.log(&format!(
            "add_b_clauses: goal_only={} start_only={} steps={} ({} clauses)",
            goal_only.len(),
            start_only.len(),
            k,
            (goal_only.len() + start_only.len()) * k
        ));
    }

    /// Solve at step_lower_bound with +a+b as hard clauses
    fn solve_at_lower_bound(&mut self) -> Option<(usize, Vec<Vec<usize>>)> {
        let k = self.step_lower_bound;
        if k == 0 {
            return None;
        }

        let t0 = Instant::now();

        self.base_csp(0);
        self.init_csp();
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

        // Add +a and +b as hard clauses
        if self.config.use_a {
            self.add_a_clauses(k);
        }
        if self.config.use_b {
            self.add_b_clauses(k);
        }

        let t1 = Instant::now();
        let time_encode = t1.duration_since(t0);

        let assumptions = vec![self.block_lit[&k]];
        let sat = self.solver.solve_with_assumptions(&assumptions);

        let t2 = Instant::now();
        let time_solve = t2.duration_since(t1);

        self.logger.log(&format!(
            "step={:3}: encode={:.3}s solve={:.3}s total={:.3}s vars={} clauses={} sat={} (lower_bound)",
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
            Some((k, path))
        } else {
            None
        }
    }

    /// Continue solving from step_lower_bound + 1 with a fresh solver (no +b)
    fn solve_from_lower_bound_plus_one(&mut self, isrp: &ISRP, max_steps: usize) -> Option<(usize, Vec<Vec<usize>>)> {
        let start_step = self.step_lower_bound + 1;
        if start_step > max_steps {
            return None;
        }

        self.logger.log(&format!("creating fresh solver for k > {}", self.step_lower_bound));

        // Create fresh solver without +a+b
        let mut config = self.config.clone();
        config.use_a = false;
        config.use_b = false;

        // Re-use the same logger to keep timing continuous
        let logger = Logger::with_start(self.logger.start_time(), self.logger.is_verbose());

        let mut fresh_solver = FullSolverV4::new(isrp, config, false, Some(logger));
        fresh_solver.base_csp(0);
        fresh_solver.init_csp();

        for k in start_step..=max_steps {
            let t0 = Instant::now();

            fresh_solver.base_csp(k);
            fresh_solver.goal_csp(k);

            if fresh_solver.config.use_d1 {
                fresh_solver.hint_start(k);
            }
            if fresh_solver.config.use_d2 {
                fresh_solver.hint_goal(k);
            }
            if fresh_solver.config.use_d3 {
                fresh_solver.hint_common(k);
            }
            if fresh_solver.config.use_d4 {
                fresh_solver.hint_common_stay(k);
            }
            if fresh_solver.config.use_oc {
                fresh_solver.once_constraints(k);
            }

            let t1 = Instant::now();
            let time_encode = t1.duration_since(t0);

            let assumptions: Vec<i32> = (start_step..=k)
                .map(|i| {
                    let bl = fresh_solver.block_lit[&i];
                    if i < k { -bl } else { bl }
                })
                .collect();

            let sat = fresh_solver.solver.solve_with_assumptions(&assumptions);

            let t2 = Instant::now();
            let time_solve = t2.duration_since(t1);

            fresh_solver.logger.log(&format!(
                "step={:3}: encode={:.3}s solve={:.3}s total={:.3}s vars={} clauses={} sat={}",
                k,
                time_encode.as_secs_f64(),
                time_solve.as_secs_f64(),
                t2.duration_since(t0).as_secs_f64(),
                fresh_solver.dimacs_counter,
                fresh_solver.num_clauses,
                sat
            ));

            if sat {
                let path = fresh_solver.extract_path(k);
                fresh_solver.logger.log(&format!("found solution in {} steps", k));
                return Some((k, path));
            } else {
                let block = fresh_solver.block_lit[&k];
                fresh_solver.add_clause(&[-block]);
            }
        }

        fresh_solver.logger.log(&format!("no solution found within {} steps", max_steps));
        None
    }

    pub fn solve(&mut self, isrp: &ISRP, max_steps: usize) -> Option<(usize, Vec<Vec<usize>>)> {
        self.logger.log(&format!("FullSolverV4 using CaDiCaL {}", CaDiCaL3Solver::version()));
        self.logger.log(&format!("config: {}", self.config.description()));
        if self.config.use_clique {
            self.logger.log(&format!(
                "clique partition: {} cliques for {} vertices",
                self.cliques.len(),
                self.n
            ));
        }
        self.logger.log(&format!(
            "step lower bound: {} (start_only={}, goal_only={})",
            self.step_lower_bound,
            self.init.difference(&self.goal).count(),
            self.goal.difference(&self.init).count()
        ));

        // First try at step_lower_bound with +a+b as hard clauses
        if self.step_lower_bound >= 1 && self.step_lower_bound <= max_steps {
            if let Some(result) = self.solve_at_lower_bound() {
                return Some(result);
            }
        }

        // If UNSAT, continue with fresh solver from step_lower_bound + 1
        self.solve_from_lower_bound_plus_one(isrp, max_steps)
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
        let mut solver = FullSolverV4::new(isrp, config, verbose, None);
        solver.solve(isrp, max_steps)
    }

    pub fn cadical_version() -> String {
        CaDiCaL3Solver::version()
    }
}
