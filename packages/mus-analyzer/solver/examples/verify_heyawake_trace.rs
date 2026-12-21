//! Usage: cargo run --release --example verify_heyawake_trace -- URL trace.json
//! This is deliberately outside the production search path.
#[path = "../tests/heyawake/support.rs"]
mod common;
use solver::explain::Analysis;
use solver::model::SolveOptions;
use solver::puzzle::Puzzle;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 3, "verify_heyawake_trace URL trace.json");
    let puzzle = Puzzle::from_url(&args[1]).unwrap();
    assert!(matches!(puzzle, Puzzle::Heyawake { .. }));
    let value: serde_json::Value =
        serde_json::from_reader(std::fs::File::open(&args[2]).unwrap()).unwrap();
    let trace: Analysis = serde_json::from_value(value).unwrap();
    let mut model = puzzle.build(&SolveOptions::default()).unwrap();
    common::verify(&mut model, &trace);
    println!(
        "verified {} steps; {} SAT checks",
        trace.steps.len(),
        model.oracle.calls
    );
}
