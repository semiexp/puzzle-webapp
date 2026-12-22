//! A guarded, nonempty cycle on an undirected graph, with optional grouping
//! of established lines in explanations. Board coordinates belong to the caller.
mod paths;
pub use paths::KnownLines;

use crate::explain::{AnswerId, Rule};
use cspuz_rs::graph::{Graph, active_edges_single_cycle};
use cspuz_rs::solver::{BoolVar, Solver, any};

/// Register the loop at the next rule/guard ID. `edge_ids[i]` is the answer
/// for edge `i` of `graph`; other answers (e.g. shaded cells) are independent.
/// When selected, exactly one nonempty connected cycle is allowed.
///
/// Pass the returned positive premise variables to
/// [`CspOracle::with_positive_premises`](crate::explain::oracle::CspOracle::with_positive_premises)
/// for the same answer table. Call [`StepContext::update`](crate::model::StepContext::update)
/// on the returned `KnownLines` between explanation steps.
pub fn add_rule(
    solver: &mut Solver<'_>,
    graph: &Graph,
    answers: &[BoolVar],
    edge_ids: Vec<AnswerId>,
    guards: &mut Vec<BoolVar>,
    rules: &mut Vec<Rule>,
    group_known_lines: bool,
) -> Result<(KnownLines, Vec<BoolVar>), String> {
    if guards.len() != rules.len() {
        return Err("rule/guard count mismatch".into());
    }
    if edge_ids.len() != graph.n_edges() {
        return Err("each loop edge needs one answer ID".into());
    }
    let mut seen = vec![false; answers.len()];
    for &id in &edge_ids {
        if id >= answers.len() || seen[id] {
            return Err(format!("invalid or duplicate loop edge answer ID {id}"));
        }
        seen[id] = true;
    }

    let guard = solver.bool_var();
    if edge_ids.is_empty() {
        // Keep the guard available for assumption/core queries. A literal
        // false rule would be eliminated by cspuz's initial propagation.
        let witness = solver.bool_var();
        solver.add_expr(guard.imp(&witness));
        solver.add_expr(guard.imp(!witness));
    } else {
        let edges = edge_ids.iter().map(|&id| &answers[id]);
        solver.add_expr(guard.imp(any(edges.clone())));
        // The library constraint accepts an empty cycle. With the guard off
        // it sees only false edges and leaves the actual answers unrestricted.
        active_edges_single_cycle(solver, edges.map(|edge| &guard & edge), graph);
    }

    let mut neighbors = Vec::new();
    if group_known_lines {
        let line_graph = graph.line_graph();
        for i in 0..line_graph.n_edges() {
            let (a, b) = line_graph[i];
            neighbors.push((edge_ids[a], edge_ids[b]));
        }
    }
    let bindings = KnownLines::build(solver, answers, &edge_ids, rules.len(), &guard, &neighbors);
    guards.push(guard);
    rules.push(Rule {
        weight: 1,
        scope: edge_ids,
    });
    Ok(bindings)
}
