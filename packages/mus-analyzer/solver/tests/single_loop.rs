use cspuz_rs::graph::Graph;
use cspuz_rs::solver::Solver;
use solver::explain::oracle::{CspOracle, Literal, Oracle, Probe};
use solver::explain::{Fact, Reasons, Rule};
use solver::model::StepContext;
use solver::single_loop;

fn sat(oracle: &mut CspOracle<'_>, assumptions: &[Literal]) -> bool {
    matches!(oracle.probe(assumptions), Probe::Sat(_))
}

#[test]
fn exactly_one_cycle_with_interleaved_edge_and_cell_answers() {
    // Two triangles joined by a bridge. Neither the graph nor the answer
    // numbering uses the grid geometry of either puzzle.
    let mut graph = Graph::new(6);
    for (u, v) in [(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (2, 3)] {
        graph.add_edge(u, v);
    }
    let edge_ids = [3, 0, 5, 8, 1, 6, 2];
    for group in [false, true] {
        let mut solver = Solver::new();
        let answers: Vec<_> = solver.bool_var_1d(9).into_iter().collect();
        let mut guards = vec![solver.bool_var()];
        let mut rules = vec![Rule {
            weight: 1,
            scope: vec![],
        }];
        let (mut lines, premises) = single_loop::add_rule(
            &mut solver,
            &graph,
            &answers,
            edge_ids.to_vec(),
            &mut guards,
            &mut rules,
            group,
        )
        .unwrap();
        assert_eq!(rules[1].scope, edge_ids);
        let mut oracle = CspOracle::new(solver, answers, guards).with_positive_premises(premises);
        for mask in 0..(1 << graph.n_edges()) {
            let edges: Vec<_> = edge_ids
                .iter()
                .enumerate()
                .map(|(i, &id)| {
                    Literal::Answer(Fact {
                        id,
                        value: mask & (1 << i) != 0,
                    })
                })
                .collect();
            for shaded in [true, false] {
                let mut query = edges.clone();
                query.push(Literal::Answer(Fact {
                    id: 4,
                    value: shaded,
                }));
                query.push(Literal::Answer(Fact {
                    id: 7,
                    value: !shaded,
                }));
                assert!(sat(&mut oracle, &query));
                query.push(Literal::Rule(1));
                assert_eq!(
                    sat(&mut oracle, &query),
                    mask == 0b0000111 || mask == 0b0111000
                );
            }
        }

        let mut known = vec![None; 9];
        for id in [edge_ids[0], edge_ids[1], 4] {
            known[id] = Some(true);
        }
        lines.replay_update(&mut oracle, &known);
        let mut reasons = Reasons {
            rules: vec![1],
            known: vec![edge_ids[0], 4],
            paths: vec![],
        };
        lines.describe(&mut reasons);
        if group {
            assert_eq!(reasons.paths, vec![vec![edge_ids[0], edge_ids[1]]]);
            assert_eq!(reasons.known, vec![0, 3, 4]);
        } else {
            assert!(reasons.paths.is_empty());
            assert_eq!(reasons.known, vec![3, 4]);
        }
    }
}

#[test]
fn no_candidate_edges_conflict_only_when_loop_is_required() {
    let mut solver = Solver::new();
    let answers = vec![solver.bool_var()];
    let (mut guards, mut rules) = (vec![], vec![]);
    let (_, premises) = single_loop::add_rule(
        &mut solver,
        &Graph::new(3),
        &answers,
        vec![],
        &mut guards,
        &mut rules,
        true,
    )
    .unwrap();
    let mut oracle = CspOracle::new(solver, answers, guards).with_positive_premises(premises);
    assert!(sat(&mut oracle, &[]));
    assert!(!sat(&mut oracle, &[Literal::Rule(0)]));
}

#[test]
fn invalid_edge_mapping_is_rejected_before_registering_a_rule() {
    let mut graph = Graph::new(3);
    graph.add_edge(0, 1);
    graph.add_edge(1, 2);
    let mut solver = Solver::new();
    let answers: Vec<_> = solver.bool_var_1d(2).into_iter().collect();
    let (mut guards, mut rules) = (vec![], vec![]);
    for ids in [vec![0], vec![0, 0], vec![0, 2]] {
        assert!(
            single_loop::add_rule(
                &mut solver,
                &graph,
                &answers,
                ids,
                &mut guards,
                &mut rules,
                true
            )
            .is_err()
        );
        assert!(guards.is_empty() && rules.is_empty());
    }
}
