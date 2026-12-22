use cspuz_rs::solver::{BoolVar, FALSE, Solver};
use solver::explain::oracle::{CspOracle, Literal, Oracle, Probe};
use solver::explain::{Analyzer, Fact, Rule, SearchOptions};

fn answer(id: usize, value: bool) -> Literal {
    Literal::Answer(Fact { id, value })
}
fn sat(oracle: &mut impl Oracle, literals: &[Literal]) -> bool {
    matches!(oracle.probe(literals), Probe::Sat(_))
}

fn chain() -> (CspOracle<'static>, Vec<BoolVar>) {
    let mut solver = Solver::new();
    let answers: Vec<_> = solver.bool_var_1d(4).into_iter().collect();
    let guard = solver.bool_var();
    let activations: Vec<_> = solver.bool_var_1d(2).into_iter().collect();
    for (i, activation) in activations.iter().enumerate() {
        solver.add_prenormalize_var(activation.clone());
        solver.add_expr((&guard & activation).imp(answers[i].iff(&answers[i + 1])));
    }
    solver.add_expr(guard.imp((&answers[0] & &answers[1] & &answers[2]).imp(&answers[3])));
    (CspOracle::new(solver, answers, vec![guard]), activations)
}

#[test]
fn units_enable_a_chain_only_under_its_rule_and_do_not_assert_answers() {
    let (mut oracle, links) = chain();
    let rule = Literal::Rule(0);
    assert!(sat(&mut oracle, &[rule, answer(0, true), answer(1, false)]));
    oracle.add_expr(links[0].expr());
    assert!(!sat(
        &mut oracle,
        &[rule, answer(0, true), answer(1, false)]
    ));
    assert!(sat(&mut oracle, &[rule, answer(0, true), answer(2, false)]));
    oracle.add_expr(links[1].expr());
    assert!(!sat(
        &mut oracle,
        &[rule, answer(0, true), answer(2, false)]
    ));
    assert!(!sat(
        &mut oracle,
        &[rule, answer(0, true), answer(3, false)]
    ));
    // Removing the guard disables every equivalence, even after many UNSAT probes.
    assert!(sat(
        &mut oracle,
        &[answer(0, true), answer(2, false), answer(3, false)]
    ));
    // Auxiliary units did not permanently assert any edge values.
    assert!(sat(
        &mut oracle,
        &[rule, answer(0, false), answer(1, false), answer(2, false)]
    ));
}

#[test]
fn updated_chain_shrinks_to_one_real_premise_in_the_generic_engine() {
    for activate in [false, true] {
        let (oracle, links) = chain();
        let rules = vec![Rule {
            weight: 1,
            scope: (0..4).collect(),
        }];
        let initial: Vec<_> = (0..3).map(|id| Fact { id, value: true }).collect();
        let mut analyzer =
            Analyzer::new(oracle, rules, &initial, SearchOptions::default()).unwrap();
        if activate {
            analyzer = analyzer
                .update_background(|oracle, _| {
                    for link in links {
                        oracle.add_expr(link.expr());
                    }
                })
                .unwrap();
        }
        let step = analyzer.next_step().unwrap();
        assert_eq!(step.conclusions, vec![Fact { id: 3, value: true }]);
        assert_eq!(step.reasons.rules, vec![0]);
        assert_eq!(step.reasons.known.len(), if activate { 1 } else { 3 });
        assert!(step.reasons.paths.is_empty()); // No path concept in the engine.
        assert_eq!(analyzer.background_revision(), u64::from(activate));
    }
}

#[test]
fn background_expressions_support_disjunction_negation_and_false_after_solving() {
    let mut solver = Solver::new();
    let variables: Vec<_> = solver.bool_var_1d(2).into_iter().collect();
    let mut oracle = CspOracle::new(solver, variables.clone(), vec![]);
    assert!(sat(&mut oracle, &[answer(0, true), answer(1, false)]));
    oracle.add_expr(!&variables[0] | &variables[1]);
    assert!(!sat(&mut oracle, &[answer(0, true), answer(1, false)]));
    assert!(sat(&mut oracle, &[answer(0, false), answer(1, false)]));
    oracle.add_expr(!&variables[1]);
    assert!(!sat(&mut oracle, &[answer(0, true)]));
    assert!(sat(&mut oracle, &[]));
    oracle.add_expr(FALSE);
    assert!(!sat(&mut oracle, &[]));
}

#[test]
fn updates_happen_after_the_whole_batch_and_conflicts_are_rejected() {
    let mut solver = Solver::new();
    let vars: Vec<_> = solver.bool_var_1d(3).into_iter().collect();
    let guard = solver.bool_var();
    let link = solver.bool_var();
    solver.add_prenormalize_var(link.clone());
    solver.add_expr(guard.imp(&vars[0] & &vars[1]));
    solver.add_expr(link.imp(vars[0].iff(&vars[1])));
    let oracle = CspOracle::new(solver, vars.clone(), vec![guard]);
    let mut analyzer = Analyzer::new(
        oracle,
        vec![Rule {
            weight: 1,
            scope: vec![0, 1],
        }],
        &[],
        SearchOptions::default(),
    )
    .unwrap();
    let first = analyzer.next_step().unwrap();
    assert_eq!(
        first.conclusions,
        vec![Fact { id: 0, value: true }, Fact { id: 1, value: true }]
    );
    assert_eq!(analyzer.background_revision(), 0);
    analyzer = analyzer
        .update_background(|oracle, known| {
            assert_eq!(known, &[Some(true), Some(true), None]);
            oracle.add_expr(link.expr());
        })
        .unwrap();
    assert!(analyzer.next_step().is_none());
    assert!(
        analyzer
            .update_background(|oracle, _| oracle.add_expr(!&vars[0]))
            .is_err()
    );
}
