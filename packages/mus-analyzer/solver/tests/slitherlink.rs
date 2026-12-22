mod common;
use solver::explain::{Analyzer, SearchOptions, Status};
use solver::model::SolveOptions;
use solver::puzzles::slitherlink;

#[test]
fn small_boards_normal_and_full_have_valid_complete_certificates() {
    for full in [false, true] {
        for a in [None, Some(-1), Some(0), Some(1), Some(2), Some(3), Some(4)] {
            for b in [None, Some(0), Some(3)] {
                let clues = vec![vec![a, b]];
                let trace = slitherlink::solve(full, &clues).unwrap();
                let mut model = slitherlink::build(full, &clues, &SolveOptions::default()).unwrap();
                common::verify(&mut model, &trace.analysis, true);
                // Independent puzzle formulation: enumerate every assignment on
                // this seven-edge board, then compare the projected backbone.
                let answers = cspuz_rs_puzzles::puzzles::slitherlink::enumerate_answers_slitherlink(
                    full, &clues, 128,
                );
                let answers: Vec<_> = answers
                    .iter()
                    .filter(|a| {
                        a.horizontal
                            .iter()
                            .flatten()
                            .chain(a.vertical.iter().flatten())
                            .any(|&b| b)
                    })
                    .collect();
                if answers.is_empty() {
                    assert_eq!(trace.analysis.status, Status::Unsatisfiable);
                } else {
                    let mut known = vec![None; trace.edges.len()];
                    for fact in trace.analysis.steps.iter().flat_map(|s| &s.conclusions) {
                        known[fact.id] = Some(fact.value);
                    }
                    for (id, p) in trace.edges.iter().enumerate() {
                        let values: Vec<_> = answers
                            .iter()
                            .map(|a| {
                                if p.y % 2 == 0 {
                                    a.horizontal[p.y / 2][p.x / 2]
                                } else {
                                    a.vertical[p.y / 2][p.x / 2]
                                }
                            })
                            .collect();
                        assert_eq!(
                            known[id],
                            values.iter().all(|v| *v == values[0]).then_some(values[0])
                        );
                    }
                }
                let value = serde_json::to_value(trace).unwrap();
                assert_eq!(value["version"], 2);
                assert_eq!(
                    value["display"]["title"],
                    if full {
                        "フルループ"
                    } else {
                        "スリザーリンク"
                    }
                );
                assert_eq!(value["targets"][0]["at"], serde_json::json!({"x":1,"y":0}));
                assert_eq!(value["targets"][0]["on"]["item"], "boldWall");
                assert_eq!(value["targets"][0]["off"]["item"], "cross");
                assert!(value.get("analysis").is_none());
                assert!(
                    value["rules"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|r| r.as_object().unwrap().len() == 2)
                );
            }
        }
    }
}

#[test]
fn resumed_api_and_empty_state_cli_have_consistent_results() {
    let clues = vec![vec![Some(4)]];
    let model = slitherlink::build(false, &clues, &SolveOptions::default()).unwrap();
    let mut first =
        Analyzer::new(model.oracle, model.rules, &[], SearchOptions::default()).unwrap();
    let prefix = first.next_step().unwrap();
    let mut model = slitherlink::build(false, &clues, &SolveOptions::default()).unwrap();
    let resumed = Analyzer::new(
        model.oracle,
        model.rules,
        &prefix.conclusions[..2],
        SearchOptions::default(),
    )
    .unwrap();
    let resumed = model.step_context.update(resumed).unwrap();
    assert_eq!(resumed.background_revision(), 1);
    let resumed = resumed.finish();
    assert_eq!(resumed.status, Status::Solved);
    assert_eq!(
        resumed
            .steps
            .iter()
            .map(|s| s.conclusions.len())
            .sum::<usize>(),
        2
    );
}

#[test]
fn bad_input_does_not_enter_search() {
    for clues in [
        vec![],
        vec![vec![]],
        vec![vec![None], vec![]],
        vec![vec![Some(5)]],
    ] {
        assert!(slitherlink::solve(false, &clues).is_err());
    }
    let mut options = SolveOptions::default();
    options.rule_weights.insert(99, 1);
    assert!(slitherlink::solve_with_options(false, &[vec![None]], options).is_err());
}
