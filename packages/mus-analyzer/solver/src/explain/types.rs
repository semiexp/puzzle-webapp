use super::oracle::Literal;
use serde::{Deserialize, Serialize};

pub type AnswerId = usize;
pub type RuleId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Fact {
    pub id: AnswerId,
    pub value: bool,
}

impl Fact {
    pub fn opposite(self) -> Self {
        Self {
            value: !self.value,
            ..self
        }
    }
}

/// Search metadata; labels and board coordinates belong to the puzzle adapter.
#[derive(Clone, Debug)]
pub struct Rule {
    /// Zero is allowed: zero selection cost does not mean always enabled.
    pub weight: u32,
    pub scope: Vec<AnswerId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Reasons {
    pub rules: Vec<RuleId>,
    pub known: Vec<AnswerId>,
    /// Optional display annotations. The generic engine leaves this empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<Vec<AnswerId>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub reasons: Reasons,
    pub conclusions: Vec<Fact>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Solved,
    Multiple,
    Unsatisfiable,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Analysis {
    pub status: Status,
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflict: Option<Reasons>,
}

/// Bounds the number of proved targets examined per rule pool, not SAT calls.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SearchOptions {
    pub targets_per_pool: usize,
    pub scan_single_rules: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            targets_per_pool: 2,
            scan_single_rules: true,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Explanation {
    pub target: Fact,
    pub assumptions: Vec<Literal>,
}

impl Explanation {
    pub fn cost(&self, rules: &[Rule]) -> u64 {
        self.assumptions
            .iter()
            .map(|&literal| match literal {
                Literal::Rule(id) => u64::from(rules[id].weight),
                Literal::Answer(_) => 1,
            })
            .sum()
    }

    pub fn reasons(&self) -> Reasons {
        reasons(&self.assumptions)
    }
}

pub(crate) fn reasons(assumptions: &[Literal]) -> Reasons {
    let mut rules = Vec::new();
    let mut known = Vec::new();
    for &literal in assumptions {
        match literal {
            Literal::Rule(id) => rules.push(id),
            Literal::Answer(fact) => known.push(fact.id),
        }
    }
    rules.sort_unstable();
    known.sort_unstable();
    Reasons {
        rules,
        known,
        paths: Vec::new(),
    }
}
