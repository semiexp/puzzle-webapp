mod puzzles;

use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize)]
struct Request {
    version: u8,
    operation: Operation,
    #[serde(flatten)]
    puzzle: puzzles::Puzzle,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Solve,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum SolveResult<F> {
    Solved { unique: bool, facts: F },
    Unsatisfiable,
}

fn dispatch(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Request = serde_json::from_slice(input).map_err(|e| e.to_string())?;
    if request.version != 1 {
        return Err("unsupported protocol version".into());
    }
    match request.operation {
        Operation::Solve => request.puzzle.solve(),
    }
}

pub fn handle_request(input: &[u8]) -> Vec<u8> {
    dispatch(input).unwrap_or_else(|message| {
        json!({ "status": "error", "message": message })
            .to_string()
            .into_bytes()
    })
}
