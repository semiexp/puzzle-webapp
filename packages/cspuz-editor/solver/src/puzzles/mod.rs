mod yajilin;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "puzzle", content = "input", rename_all = "snake_case")]
pub(super) enum Puzzle {
    Yajilin(yajilin::Input),
}

impl Puzzle {
    pub(super) fn solve(&self) -> Result<Vec<u8>, String> {
        match self {
            Self::Yajilin(input) => serde_json::to_vec(&yajilin::solve(input)?),
        }
        .map_err(|e| e.to_string())
    }
}
