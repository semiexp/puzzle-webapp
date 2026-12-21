//! Exhaustive truth-table oracle: independent of SAT encoding and core quality.
use super::consequences::consequences;
use super::*;
use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};

#[derive(Clone)]
struct Tables {
    n: usize,
    rules: Vec<u64>,
    background: u64,
    calls: usize,
    small_cores: bool,
}

fn table(n: usize, predicate: impl Fn(usize) -> bool) -> u64 {
    (0..1 << n)
        .filter(|&m| predicate(m))
        .fold(0, |bits, m| bits | (1 << m))
}

fn on(m: usize, i: usize) -> bool {
    m & (1 << i) != 0
}
fn fact(id: usize, value: bool) -> Fact {
    Fact { id, value }
}
fn metadata(n: usize, weights: &[u32]) -> Vec<Rule> {
    weights
        .iter()
        .map(|&weight| Rule {
            weight,
            scope: (0..n).collect(),
        })
        .collect()
}

impl Tables {
    fn new(n: usize, rules: Vec<u64>) -> Self {
        Self {
            n,
            rules,
            background: table(n, |_| true),
            calls: 0,
            small_cores: false,
        }
    }

    fn models(&self, assumptions: &[Literal]) -> Vec<usize> {
        (0..1 << self.n)
            .filter(|&m| {
                self.background & (1 << m) != 0
                    && assumptions.iter().all(|a| match *a {
                        Literal::Rule(id) => self.rules[id] & (1 << m) != 0,
                        Literal::Answer(f) => on(m, f.id) == f.value,
                    })
            })
            .collect()
    }
}

impl Oracle for Tables {
    fn answer_count(&self) -> usize {
        self.n
    }
    fn rule_count(&self) -> usize {
        self.rules.len()
    }
    fn probe(&mut self, assumptions: &[Literal]) -> Probe {
        self.calls += 1;
        if let Some(&m) = self.models(assumptions).first() {
            Probe::Sat((0..self.n).map(|i| on(m, i)).collect())
        } else {
            let mut indices: Vec<_> = (0..assumptions.len()).collect();
            if self.small_cores {
                let mut i = 0;
                while i < indices.len() {
                    let mut trial = indices.clone();
                    trial.remove(i);
                    let literals: Vec<_> = trial.iter().map(|&j| assumptions[j]).collect();
                    if self.models(&literals).is_empty() {
                        indices = trial;
                    } else {
                        i += 1;
                    }
                }
            }
            Probe::Unsat {
                assumption_indices: indices,
            }
        }
    }
}

fn audit(mut oracle: Tables, rules: Vec<Rule>, initial: &[Fact], result: &Analysis) {
    let mut known = vec![None; oracle.n];
    for f in initial {
        known[f.id] = Some(f.value);
    }
    let mut full: Vec<_> = (0..rules.len()).map(Literal::Rule).collect();
    full.extend(initial.iter().copied().map(Literal::Answer));
    let solutions = oracle.models(&full);
    if solutions.is_empty() {
        assert_eq!(result.status, Status::Unsatisfiable);
        assert!(result.steps.is_empty());
        let conflict = result.conflict.as_ref().unwrap();
        let mut atoms: Vec<_> = conflict.rules.iter().copied().map(Literal::Rule).collect();
        atoms.extend(
            conflict
                .known
                .iter()
                .map(|&id| Literal::Answer(fact(id, known[id].unwrap()))),
        );
        assert!(oracle.models(&atoms.clone()).is_empty());
        for i in 0..atoms.len() {
            let mut trial = atoms.clone();
            trial.remove(i);
            assert!(!oracle.models(&trial.clone()).is_empty());
        }
        return;
    }
    for step in &result.steps {
        assert!(!step.conclusions.is_empty());
        let mut atoms: Vec<_> = step
            .reasons
            .rules
            .iter()
            .copied()
            .map(Literal::Rule)
            .collect();
        assert!(step.reasons.paths.is_empty());
        atoms.extend(
            step.reasons
                .known
                .iter()
                .map(|&id| Literal::Answer(fact(id, known[id].unwrap()))),
        );
        let assumptions = atoms.clone();
        let models = oracle.models(&assumptions);
        assert!(!models.is_empty());
        let expected: Vec<_> = unknown(&known)
            .into_iter()
            .filter_map(|id| {
                let value = on(models[0], id);
                models
                    .iter()
                    .all(|&m| on(m, id) == value)
                    .then_some(fact(id, value))
            })
            .collect();
        assert_eq!(
            step.conclusions, expected,
            "batch must be the complete backbone of its reasons"
        );
        for i in 0..atoms.len() {
            let mut trial = atoms.clone();
            let removed = trial.remove(i);
            let models = oracle.models(&trial);
            for target in &step.conclusions {
                assert!(
                    models.iter().any(|&m| on(m, target.id) != target.value),
                    "{target:?} still follows after removing {removed:?}"
                );
            }
        }
        for f in &step.conclusions {
            assert!(known[f.id].is_none());
            assert!(solutions.iter().all(|&m| on(m, f.id) == f.value));
            known[f.id] = Some(f.value);
        }
    }
    for (id, value) in known.iter().enumerate() {
        let expected = solutions.iter().all(|&m| on(m, id) == on(solutions[0], id));
        assert_eq!(value.is_some(), expected);
    }
    assert_eq!(
        result.status,
        if known.iter().all(Option::is_some) {
            Status::Solved
        } else {
            Status::Multiple
        }
    );
    // Exercise the trait on the final state as well (the table list stays unchanged).
    assert!(matches!(oracle.probe(&full), Probe::Sat(_)));
}

#[test]
fn exhaustive_two_answer_two_rule_models_and_partial_states() {
    // All 16 possible relations per rule and all 9 ternary partial states.
    // Includes inconsistent puzzles/states, forced false, empty support and multiple solutions.
    for a in 0..16 {
        for b in 0..16 {
            for state in 0..9 {
                let initial: Vec<_> = [state % 3, state / 3]
                    .into_iter()
                    .enumerate()
                    .filter_map(|(id, v)| (v != 0).then_some(fact(id, v == 2)))
                    .collect();
                for small_cores in [false, true] {
                    let mut oracle = Tables::new(2, vec![a, b]);
                    oracle.small_cores = small_cores;
                    let rules = metadata(2, &[0, 3]);
                    let result = Analyzer::new(
                        oracle.clone(),
                        rules.clone(),
                        &initial,
                        SearchOptions::default(),
                    )
                    .unwrap()
                    .finish();
                    audit(oracle, rules, &initial, &result);
                }
            }
        }
    }
}

#[test]
fn initialization_takes_one_model_and_does_not_enumerate_a_backbone() {
    let oracle = Tables::new(3, vec![table(3, |m| on(m, 0))]);
    let mut analyzer =
        Analyzer::new(oracle, metadata(3, &[1]), &[], SearchOptions::default()).unwrap();
    assert_eq!(analyzer.oracle().calls, 1);
    assert_eq!(analyzer.known(), &[None, None, None]);
    let step = analyzer.next_step().unwrap();
    assert_eq!(step.conclusions, vec![fact(0, true)]);
    assert!(analyzer.next_step().is_none());
    assert_eq!(analyzer.status(), Some(Status::Multiple));
    assert!(analyzer.next_step().is_none());
    assert_eq!(analyzer.finish().steps.len(), 1);
}

#[test]
fn rule_weights_choose_a_cheaper_alternative_and_zero_is_not_background() {
    for weights in [[1, 7], [7, 1], [0, 7]] {
        let oracle = Tables::new(1, vec![table(1, |m| on(m, 0)); 2]);
        let result = Analyzer::new(
            oracle.clone(),
            metadata(1, &weights),
            &[],
            SearchOptions::default(),
        )
        .unwrap()
        .finish();
        assert_eq!(
            result.steps[0].reasons.rules,
            vec![usize::from(weights[1] < weights[0])]
        );
        audit(oracle, metadata(1, &weights), &[], &result);
    }
}

#[test]
fn cheaper_combination_can_beat_an_expensive_single_rule() {
    let oracle = Tables::new(
        2,
        vec![
            table(2, |m| on(m, 0)),
            table(2, |m| on(m, 1)),
            table(2, |m| !on(m, 1) || on(m, 0)),
        ],
    );
    let result = Analyzer::new(
        oracle.clone(),
        metadata(2, &[9, 1, 1]),
        &[],
        SearchOptions {
            scan_single_rules: false,
            targets_per_pool: 1,
        },
    )
    .unwrap()
    .finish();
    // Rule 1 alone gives the first step. Once its fact is known, both
    // cheap rules are needed to deduce the original target without premises.
    assert_eq!(result.steps[0].reasons.rules, vec![1]);
    assert_eq!(result.steps[0].conclusions, vec![fact(1, true)]);
    assert_eq!(result.steps[1].reasons.rules, vec![1, 2]);
    assert_eq!(result.steps[1].conclusions, vec![fact(0, true)]);
    audit(oracle, metadata(2, &[9, 1, 1]), &[], &result);
}

#[test]
fn reduction_can_drop_the_seed_for_facts_outside_the_pool() {
    // Only the pair and the known premise together force the local target 0.
    // Each rule alone forces a different fact outside the search scope.
    let oracle = Tables::new(
        4,
        vec![
            table(4, |m| on(m, 1) && (!on(m, 3) || on(m, 2) || on(m, 0))),
            table(4, |m| !on(m, 2)),
        ],
    );
    let rules = vec![
        Rule {
            weight: 1,
            scope: vec![0, 3]
        };
        2
    ];
    let initial = [fact(3, true)];
    let result = Analyzer::new(
        oracle.clone(),
        rules.clone(),
        &initial,
        SearchOptions::default(),
    )
    .unwrap()
    .finish();

    assert_eq!(result.steps.len(), 3);
    for step in &result.steps[..2] {
        assert!(step.reasons.known.is_empty());
        match step.reasons.rules.as_slice() {
            [0] => assert_eq!(step.conclusions, vec![fact(1, true)]),
            [1] => assert_eq!(step.conclusions, vec![fact(2, false)]),
            rules => panic!("expected a single rule, got {rules:?}"),
        }
    }
    assert_eq!(result.steps[2].conclusions, vec![fact(0, true)]);
    audit(oracle, rules, &initial, &result);
}

#[test]
fn joint_minimization_can_keep_an_equivalence_rule_to_save_premises() {
    // Three known values. The equivalence rule is redundant under ALL known
    // facts, but one representative + this rule beats three separate premises.
    let oracle = Tables::new(
        4,
        vec![
            table(4, |m| on(m, 0) == on(m, 1) && on(m, 1) == on(m, 2)),
            table(4, |m| !(on(m, 0) && on(m, 1) && on(m, 2)) || on(m, 3)),
        ],
    );
    let rules = metadata(4, &[1, 1]);
    let initial = [fact(0, true), fact(1, true), fact(2, true)];
    let result = Analyzer::new(
        oracle.clone(),
        rules.clone(),
        &initial,
        SearchOptions::default(),
    )
    .unwrap()
    .finish();
    assert_eq!(result.steps[0].reasons.rules, vec![0, 1]);
    assert_eq!(result.steps[0].reasons.known.len(), 1);
    audit(oracle, rules, &initial, &result);
}

#[test]
fn background_updates_refresh_the_model_and_invalidate_termination() {
    let oracle = Tables::new(3, vec![]);
    let mut analyzer = Analyzer::new(
        oracle,
        vec![],
        &[fact(0, true), fact(1, true)],
        SearchOptions::default(),
    )
    .unwrap();
    assert!(analyzer.next_step().is_none());
    assert_eq!(analyzer.status(), Some(Status::Multiple));
    let calls = analyzer.oracle().calls;
    analyzer = analyzer
        .update_background(|oracle, known| {
            assert_eq!(known, &[Some(true), Some(true), None]);
            // Sound under the current established state, but not an asserted answer.
            oracle.background &= table(3, |m| on(m, 0) == on(m, 1));
        })
        .unwrap();
    assert_eq!(analyzer.oracle().calls, calls + 1);
    assert_eq!(analyzer.background_revision(), 1);
    assert_eq!(analyzer.status(), None);
    assert_eq!(analyzer.reference, vec![true, true, false]);
    assert!(analyzer.next_step().is_none());
    assert_eq!(analyzer.status(), Some(Status::Multiple));
    analyzer = analyzer.update_background(|_, _| {}).unwrap();
    assert_eq!(analyzer.background_revision(), 2);
    assert!(analyzer.next_step().is_none());
}

#[test]
fn invalid_updates_cannot_leave_a_usable_analyzer() {
    let make = || {
        Analyzer::new(
            Tables::new(1, vec![]),
            vec![],
            &[fact(0, true)],
            SearchOptions::default(),
        )
        .unwrap()
    };
    assert!(
        make()
            .update_background(|oracle, _| oracle.background = 0)
            .is_err()
    );
    assert!(make().update_background(|oracle, _| oracle.n = 2).is_err());
    assert!(
        make()
            .update_background(|oracle, _| oracle.rules.push(3))
            .is_err()
    );
    let unsat = Analyzer::new(
        Tables::new(1, vec![0]),
        metadata(1, &[1]),
        &[],
        SearchOptions::default(),
    )
    .unwrap();
    assert!(
        unsat
            .update_background(|_, _| panic!("must reject before callback"))
            .is_err()
    );
}

#[test]
fn local_pair_can_beat_an_unrelated_full_pool_target() {
    // The first three rules together force !a. The last two force d.
    let oracle = Tables::new(
        5,
        vec![
            table(5, |m| !on(m, 0) || on(m, 1)),
            table(5, |m| !on(m, 1) || on(m, 2)),
            table(5, |m| !on(m, 2) || !on(m, 0)),
            table(5, |m| on(m, 3) || on(m, 4)),
            table(5, |m| on(m, 3) || !on(m, 4)),
        ],
    );
    let rules = [[0, 1], [1, 2], [2, 0], [3, 4], [3, 4]].map(|scope| Rule {
        weight: 1,
        scope: scope.to_vec(),
    });
    let options = SearchOptions {
        targets_per_pool: 1,
        ..SearchOptions::default()
    };
    let mut analyzer = Analyzer::new(oracle, rules.to_vec(), &[], options).unwrap();
    let step = analyzer.next_step().unwrap();
    assert_eq!(step.reasons.rules, vec![3, 4]);
    assert_eq!(step.conclusions, vec![fact(3, true)]);
}

#[test]
fn full_pool_finds_joint_deductions_and_rejects_multi_flip_shortcuts() {
    let xor = table(2, |m| on(m, 0) != on(m, 1));
    let oracle = Tables::new(2, vec![xor]);
    let result = Analyzer::new(oracle, metadata(2, &[1]), &[], SearchOptions::default())
        .unwrap()
        .finish();
    assert_eq!(result.status, Status::Multiple);
    assert!(result.steps.is_empty());
    let oracle = Tables::new(2, vec![xor, table(2, |m| on(m, 0) || !on(m, 1))]);
    let result = Analyzer::new(
        oracle.clone(),
        metadata(2, &[1, 1]),
        &[],
        SearchOptions::default(),
    )
    .unwrap()
    .finish();
    assert_eq!(result.steps[0].reasons.rules, vec![0, 1]);
    assert_eq!(
        result.steps[0].conclusions,
        vec![fact(0, true), fact(1, false)]
    );
    audit(oracle, metadata(2, &[1, 1]), &[], &result);
}

#[test]
fn empty_background_unsat_background_and_no_rules() {
    for background in [0, table(2, |m| on(m, 1)), table(2, |_| true)] {
        let mut oracle = Tables::new(2, vec![]);
        oracle.background = background;
        let result = Analyzer::new(oracle.clone(), vec![], &[], SearchOptions::default())
            .unwrap()
            .finish();
        audit(oracle, vec![], &[], &result);
    }
    let result = Analyzer::new(
        Tables::new(0, vec![]),
        vec![],
        &[],
        SearchOptions::default(),
    )
    .unwrap()
    .finish();
    assert_eq!(result.status, Status::Solved);
}

#[test]
fn invalid_configuration_is_rejected_at_the_boundary() {
    let oracle = Tables::new(1, vec![3]);
    let rules = metadata(1, &[1]);
    assert!(
        Analyzer::new(
            oracle.clone(),
            rules.clone(),
            &[fact(1, true)],
            SearchOptions::default()
        )
        .is_err()
    );
    assert!(
        Analyzer::new(
            oracle.clone(),
            rules.clone(),
            &[fact(0, true), fact(0, false)],
            SearchOptions::default()
        )
        .is_err()
    );
    assert!(
        Analyzer::new(
            oracle.clone(),
            rules.clone(),
            &[],
            SearchOptions {
                targets_per_pool: 0,
                ..SearchOptions::default()
            }
        )
        .is_err()
    );
    let mut invalid = rules;
    invalid[0].scope = vec![1];
    assert!(Analyzer::new(oracle, invalid, &[], SearchOptions::default()).is_err());
}

#[test]
fn a_pair_can_expose_a_bare_rule_outside_its_own_scope() {
    let oracle = Tables::new(
        3,
        vec![
            table(3, |m| on(m, 2)),
            table(3, |m| on(m, 1)),
            table(3, |_| true),
        ],
    );
    let rules = vec![
        Rule {
            weight: 1,
            scope: vec![0],
        },
        Rule {
            weight: 1,
            scope: vec![1],
        },
        Rule {
            weight: 3,
            scope: vec![0, 2],
        },
    ];
    let result = Analyzer::new(oracle.clone(), rules.clone(), &[], SearchOptions::default())
        .unwrap()
        .finish();
    assert_eq!(result.steps[0].reasons.rules, vec![0]);
    assert_eq!(result.steps[0].conclusions, vec![fact(2, true)]);
    audit(oracle, rules, &[], &result);
}

#[test]
fn a_bare_target_can_be_outside_the_singleton_candidate_quota() {
    let oracle = Tables::new(
        5,
        vec![
            table(5, |m| on(m, 2) && (!on(m, 0) || on(m, 1))),
            table(5, |m| on(m, 3)),
        ],
    );
    // The scopes only intersect on the known answer, so there is no pair.
    let rules = vec![
        Rule {
            weight: 1,
            scope: vec![0, 1, 2],
        },
        Rule {
            weight: 1,
            scope: vec![0, 3, 4],
        },
    ];
    let initial = [fact(0, true)];
    let options = SearchOptions {
        targets_per_pool: 1,
        ..SearchOptions::default()
    };
    let mut winners = [false; 2];
    for seed in 0..16 {
        let mut priorities = [0, 1, 2, 3, 4];
        priorities.shuffle(&mut StdRng::seed_from_u64(seed));
        // If the draw picks the premise-dependent target 1 for rule 0,
        // rule 1 wins on cost. Otherwise rule 0 wins the tie on rule ID.
        let winner = usize::from(priorities[1] < priorities[2]);
        let proof = first_proof_with_seed(&oracle, &rules, &initial, &options, seed);
        assert_eq!(proof.assumptions, vec![Literal::Rule(winner)]);
        winners[winner] = true;
    }
    assert_eq!(winners, [true, true]);
}

fn first_proof_with_seed(
    oracle: &Tables,
    rules: &[Rule],
    initial: &[Fact],
    options: &SearchOptions,
    seed: u64,
) -> types::Explanation {
    let mut analyzer =
        Analyzer::new(oracle.clone(), rules.to_vec(), initial, options.clone()).unwrap();
    analyzer
        .search
        .find(
            &mut analyzer.oracle,
            rules,
            &analyzer.known,
            &analyzer.reference,
            options,
            &mut StdRng::seed_from_u64(seed),
        )
        .unwrap()
}

#[test]
fn limited_search_samples_forced_targets_in_all_pools() {
    let forced = table(5, |m| on(m, 0) && on(m, 2) && on(m, 4));
    let oracle = Tables::new(5, vec![forced, table(5, |_| true)]);
    for limit in [1, 2, 3] {
        for seed in 0..16 {
            let mut priorities = [0, 1, 2, 3, 4];
            priorities.shuffle(&mut StdRng::seed_from_u64(seed));
            let mut targets = [0, 2, 4];
            targets.sort_by_key(|&id| priorities[id]);
            let expected = *targets[..limit].iter().min().unwrap();
            // Full fallback, batched local scan, and cached bare-rule fast path.
            for (scan_single_rules, weight) in [(false, 1), (true, 0), (true, 1)] {
                let options = SearchOptions {
                    targets_per_pool: limit,
                    scan_single_rules,
                };
                let proof =
                    first_proof_with_seed(&oracle, &metadata(5, &[weight, 2]), &[], &options, seed);
                assert_eq!(proof.target, fact(expected, true));
            }
        }
    }
}

#[test]
fn joint_unsat_does_not_force_either_member() {
    let mut oracle = Tables::new(
        4,
        vec![table(4, |m| (on(m, 0) || on(m, 1)) && on(m, 2) && on(m, 3))],
    );
    for small_cores in [false, true] {
        oracle.small_cores = small_cores;
        let guard = [Literal::Rule(0)];
        let reference = [true; 4];
        assert_eq!(
            consequences(&mut oracle, &guard, &reference, &[0, 1, 2, 3], None),
            vec![fact(2, true), fact(3, true)]
        );
        assert_eq!(
            consequences(&mut oracle, &guard, &reference, &[0, 1, 2, 3], Some(1)),
            vec![fact(2, true)]
        );
    }
}

#[test]
fn a_guarded_update_invalidates_a_previously_unproductive_rule() {
    let oracle = Tables::new(
        3,
        vec![
            table(3, |_| true),
            table(3, |m| on(m, 0)),
            table(3, |m| on(m, 1)),
        ],
    );
    let rules = vec![
        Rule {
            weight: 1,
            scope: vec![2],
        },
        Rule {
            weight: 1,
            scope: vec![0],
        },
        Rule {
            weight: 2,
            scope: vec![1],
        },
    ];
    let mut analyzer = Analyzer::new(oracle, rules, &[], SearchOptions::default()).unwrap();
    assert_eq!(analyzer.next_step().unwrap().reasons.rules, vec![1]);
    let mut analyzer = analyzer
        .update_rule_background(0, |o, _| o.rules[0] &= table(3, |m| on(m, 2)))
        .unwrap();
    assert_eq!(analyzer.next_step().unwrap().reasons.rules, vec![0]);
}
