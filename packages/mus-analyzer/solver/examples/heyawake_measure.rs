//! Work-only comparison helper; does not change the search algorithm.
use cspuz_rs_puzzles::puzzles::heyawake as reference;
use serde_json::json;
use solver::model::SolveOptions;
use solver::puzzles::heyawake;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let (borders, clues) = reference::deserialize_problem(&args[1]).unwrap();
    let options = SolveOptions::default();
    let started = std::time::Instant::now();
    let mut model = heyawake::build(&borders, &clues, &options).unwrap();
    if let Some(weight) = args.get(2) {
        model.rules.last_mut().unwrap().weight = weight.parse().unwrap();
    }
    let metadata: Vec<_> = model
        .rules
        .iter()
        .map(|r| {
            json!({
                "weight": r.weight, "scope": r.scope,
            })
        })
        .collect();
    let trace = model.solve(options.search).unwrap();
    let elapsed = started.elapsed().as_secs_f64();
    let mut known = vec![None; borders.vertical.len() * (borders.vertical[0].len() + 1)];
    for step in &trace.analysis.steps {
        for fact in &step.conclusions {
            known[fact.id] = Some(fact.value);
        }
    }
    let expected: Vec<_> = reference::solve_heyawake(&borders, &clues)
        .unwrap()
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(known, expected);
    serde_json::to_writer(
        std::io::stdout().lock(),
        &json!({
            "trace": trace, "metadata": metadata, "seconds": elapsed,
            "reference_matches": true,
            "problem": {"puzzle": "heyawake", "borders": {
                "horizontal": borders.horizontal, "vertical": borders.vertical
            }, "clues": clues},
        }),
    )
    .unwrap();
}
