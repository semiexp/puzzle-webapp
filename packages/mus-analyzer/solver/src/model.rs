//! Model construction, solve options and traces shared by puzzle adapters.
pub use crate::display::DisplayRule;
use crate::display::Presentation;
use crate::explain::oracle::CspOracle;
use crate::explain::{Analysis, Analyzer, Reasons, Rule as SearchRule, SearchOptions};
use cspuz_rs::solver::{BoolExpr, BoolVar, Config, IntExpr, Solver, count_true};
use cspuz_solver_backend::board::{Board, Item};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Point {
    pub y: usize,
    pub x: usize,
}

pub struct Trace {
    pub(crate) presentation: Presentation,
    pub board: Value,
    pub edges: Vec<Point>,
    pub rules: Vec<DisplayRule>,
    pub analysis: Analysis,
}

/// Optional problem input and search settings.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SolveOptions {
    #[serde(deserialize_with = "deserialize_rule_weights")]
    pub rule_weights: BTreeMap<usize, u32>,
    /// Do not attach known-line equivalences to these rules. Currently only
    /// the loop rule supplies them; local rules never do. This is not a veto
    /// of equivalences attached to a different selected rule.
    pub separate_premises: Vec<usize>,
    pub search: SearchOptions,
}

// Flattened/tagged serde inputs buffer JSON keys as strings.
fn deserialize_rule_weights<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<usize, u32>, D::Error> {
    let raw = BTreeMap::<String, u32>::deserialize(deserializer)?;
    let mut weights = BTreeMap::new();
    for (key, value) in raw {
        let id: usize = key.parse().map_err(serde::de::Error::custom)?;
        if key != id.to_string() {
            return Err(serde::de::Error::custom(
                "rule IDs must be canonical nonnegative integers",
            ));
        }
        weights.insert(id, value);
    }
    Ok(weights)
}

/// Puzzle-specific background updates between explanation steps.
pub trait StepContext {
    fn update<'a>(
        &mut self,
        analyzer: Analyzer<CspOracle<'a>>,
    ) -> Result<Analyzer<CspOracle<'a>>, String> {
        Ok(analyzer)
    }

    /// Expand reasons using the background that was active at the start of this step.
    fn describe(&self, _reasons: &mut Reasons) {}

    /// Apply the same updates when independently replaying a proof.
    fn replay_update(&mut self, _oracle: &mut CspOracle<'_>, _known: &[Option<bool>]) {}
}

impl StepContext for () {}

/// The puzzle adapter constructs the model and presentation separately.
pub struct PuzzleModel {
    presentation: Presentation,
    pub oracle: CspOracle<'static>,
    pub rules: Vec<SearchRule>,
    pub display_rules: Vec<DisplayRule>,
    pub board: Value,
    pub edges: Vec<Point>,
    pub step_context: Box<dyn StepContext>,
}

impl PuzzleModel {
    pub fn solve(mut self, search: SearchOptions) -> Result<Trace, String> {
        let mut analyzer = Analyzer::new(self.oracle, self.rules, &[], search)?;
        let stats = std::env::var_os("MUS_STATS").is_some();
        let started = std::time::Instant::now();
        let mut number = 0;
        let mut steps = Vec::new();
        loop {
            analyzer = self.step_context.update(analyzer)?;
            let Some(mut step) = analyzer.next_step() else {
                break;
            };
            // Describe the proof before the next step updates the background.
            self.step_context.describe(&mut step.reasons);
            number += 1;
            if stats {
                eprintln!(
                    "step {number}: {} conclusions, {} rules, {} SAT calls total, {:.3}s",
                    step.conclusions.len(),
                    step.reasons.rules.len(),
                    analyzer.oracle().calls,
                    started.elapsed().as_secs_f64()
                );
            }
            steps.push(step);
        }
        let mut analysis = analyzer.finish();
        analysis.steps = steps;
        Ok(Trace {
            presentation: self.presentation,
            board: self.board,
            edges: self.edges,
            rules: self.display_rules,
            analysis,
        })
    }
}

pub(crate) struct ModelBuilder {
    pub answers: Vec<BoolVar>,
    pub solver: Solver<'static>,
    pub(crate) guards: Vec<BoolVar>,
    pub(crate) rules: Vec<SearchRule>,
    pub(crate) display_rules: Vec<DisplayRule>,
}

impl ModelBuilder {
    pub fn new(answer_count: usize) -> Result<Self, String> {
        let mut solver = Solver::with_config(Config {
            backend: "glucose".parse()?,
            // Keep impossible guards available for conflict extraction.
            use_constant_propagation: false,
            ..Config::default()
        });
        let answers = solver.bool_var_1d(answer_count).into_iter().collect();
        Ok(Self {
            answers,
            solver,
            guards: vec![],
            rules: vec![],
            display_rules: vec![],
        })
    }

    pub fn count(&self, ids: &[usize]) -> IntExpr {
        count_true(ids.iter().map(|&i| &self.answers[i]))
    }

    pub fn rule_guard(
        &mut self,
        label: String,
        highlight: Option<Item>,
        scope: Vec<usize>,
    ) -> BoolVar {
        let guard = self.solver.bool_var();
        self.guards.push(guard.clone());
        self.rules.push(SearchRule { weight: 1, scope });
        self.display_rules.push(DisplayRule { label, highlight });
        guard
    }

    pub fn add_rule(
        &mut self,
        label: String,
        highlight: Option<Item>,
        scope: Vec<usize>,
        expr: BoolExpr,
    ) {
        let guard = self.rule_guard(label, highlight, scope);
        self.solver.add_expr(guard.imp(expr));
    }

    pub fn finish(
        mut self,
        presentation: Presentation,
        board: Board,
        options: &SolveOptions,
    ) -> Result<PuzzleModel, String> {
        for (&id, &weight) in &options.rule_weights {
            let rule = self
                .rules
                .get_mut(id)
                .ok_or_else(|| format!("rule_weights: invalid rule ID {id}"))?;
            rule.weight = weight;
        }
        for &id in &options.separate_premises {
            if id >= self.rules.len() {
                return Err(format!("separate_premises: invalid rule ID {id}"));
            }
        }
        let mut board = serde_json::from_str::<serde_json::Map<String, Value>>(&board.to_json())
            .map_err(|err| format!("could not serialize the initial board: {err}"))?;
        // The initial board contains only clues. The trace reports solve status separately.
        board.remove("hasAnswer");
        Ok(PuzzleModel {
            presentation,
            board: Value::Object(board),
            step_context: Box::new(()),
            oracle: CspOracle::new(self.solver, self.answers, self.guards),
            edges: vec![],
            rules: self.rules,
            display_rules: self.display_rules,
        })
    }
}
