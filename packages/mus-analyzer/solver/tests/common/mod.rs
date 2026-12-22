use solver::explain::oracle::{Literal, Oracle, Probe};
use solver::explain::{Analysis, Fact, Status};
use solver::model::PuzzleModel;

fn is_sat(oracle: &mut impl Oracle, literals: &[Literal]) -> bool {
    matches!(oracle.probe(literals), Probe::Sat(_))
}

/// Replays the step-local background; checks raw representative minimality,
/// complete closure, legacy display expansion, and the ORIGINAL puzzle backbone.
pub fn verify(model: &mut PuzzleModel, trace: &Analysis, lines_enabled: bool) {
    // A cell-centred line is horizontal at odd y; a vertex-centred wall at even y.
    let horizontal_parity = usize::from(model.board["defaultStyle"] == "grid");
    let oracle = &mut model.oracle;
    let n = oracle.answer_count();
    let mut known = vec![None; n];
    let all_rules: Vec<_> = (0..oracle.rule_count()).map(Literal::Rule).collect();
    if trace.status == Status::Unsatisfiable {
        assert!(trace.steps.is_empty());
        let reasons = trace.conflict.as_ref().unwrap();
        assert!(reasons.known.is_empty() && reasons.paths.is_empty());
        let proof: Vec<_> = reasons.rules.iter().copied().map(Literal::Rule).collect();
        assert!(!is_sat(oracle, &proof));
        for i in 0..proof.len() {
            let mut trial = proof.clone();
            trial.remove(i);
            assert!(is_sat(oracle, &trial));
        }
        return;
    }
    let Probe::Sat(reference) = oracle.probe(&all_rules) else {
        panic!("unexpected full-model UNSAT")
    };
    // Save the original backbone BEFORE any contextual equivalences are added.
    // Checking only the final augmented theory could hide an unsound update.
    let original_forced: Vec<_> = (0..n)
        .map(|id| {
            let mut query = all_rules.clone();
            query.push(Literal::Answer(Fact {
                id,
                value: !reference[id],
            }));
            !is_sat(oracle, &query)
        })
        .collect();
    for step in &trace.steps {
        model.step_context.replay_update(oracle, &known);
        let reasons = &step.reasons;
        assert!(!step.conclusions.is_empty());
        let loop_rule = model.rules.len() - 1;
        let can_use_lines = lines_enabled && reasons.rules.contains(&loop_rule);
        if !can_use_lines {
            assert!(reasons.paths.is_empty());
        }
        let mut used = vec![false; n];
        let mut proof: Vec<_> = reasons.rules.iter().copied().map(Literal::Rule).collect();
        for path in &reasons.paths {
            assert!(path.len() >= 2);
            // Independently reconstruct the established line from board geometry,
            // not from KnownLines' internal adjacency or its display helper.
            let touches = |a: usize, b: usize| {
                let ends = |id: usize| {
                    let p = &model.edges[id];
                    if p.y % 2 == horizontal_parity {
                        [(p.y, p.x - 1), (p.y, p.x + 1)]
                    } else {
                        [(p.y - 1, p.x), (p.y + 1, p.x)]
                    }
                };
                ends(a).iter().any(|p| ends(b).contains(p))
            };
            let mut reached = vec![path[0]];
            let mut i = 0;
            while i < reached.len() {
                for (v, value) in known[..model.edges.len()].iter().enumerate() {
                    if *value == Some(true) && touches(reached[i], v) && !reached.contains(&v) {
                        reached.push(v);
                    }
                }
                i += 1;
            }
            reached.sort_unstable();
            let mut sorted = path.clone();
            sorted.sort_unstable();
            assert_eq!(reached, sorted);
            for &id in path {
                assert!(reasons.known.contains(&id));
                assert_eq!(known[id], Some(true));
                assert!(!used[id]);
                used[id] = true;
            }
            // First member is the actual representative used by the engine.
            proof.push(Literal::Answer(Fact {
                id: path[0],
                value: true,
            }));
        }
        for &id in &reasons.known {
            if !used[id] {
                proof.push(Literal::Answer(Fact {
                    id,
                    value: known[id].unwrap(),
                }));
                used[id] = true;
            }
        }
        assert!(
            is_sat(oracle, &proof),
            "an inconsistent proof would justify everything"
        );
        // Expanded display facts must follow from the raw representative proof.
        for &id in &reasons.known {
            let mut query = proof.clone();
            query.push(Literal::Answer(Fact {
                id,
                value: !known[id].unwrap(),
            }));
            assert!(!is_sat(oracle, &query));
        }
        let mut expected = Vec::new();
        for id in 0..n {
            if known[id].is_some() {
                continue;
            }
            let mut query = proof.clone();
            query.push(Literal::Answer(Fact {
                id,
                value: !reference[id],
            }));
            if !is_sat(oracle, &query) {
                expected.push(Fact {
                    id,
                    value: reference[id],
                });
            }
        }
        assert_eq!(step.conclusions, expected);
        for i in 0..proof.len() {
            let mut trial = proof.clone();
            let removed = trial.remove(i);
            for target in &step.conclusions {
                trial.push(Literal::Answer(target.opposite()));
                assert!(
                    is_sat(oracle, &trial),
                    "{target:?} still follows after removing {removed:?}"
                );
                trial.pop();
            }
        }
        for f in &step.conclusions {
            assert!(
                original_forced[f.id],
                "context manufactured a puzzle conclusion"
            );
            assert_eq!(f.value, reference[f.id]);
            assert!(known[f.id].replace(f.value).is_none());
        }
    }
    for id in 0..n {
        assert_eq!(original_forced[id], known[id].is_some());
    }
    assert_eq!(
        trace.status,
        if known.iter().all(Option::is_some) {
            Status::Solved
        } else {
            Status::Multiple
        }
    );
}
