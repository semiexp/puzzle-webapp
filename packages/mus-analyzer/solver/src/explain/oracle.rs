//! The only part of the engine that knows cspuz's variable types.
use super::{AnswerId, Fact, RuleId};
use cspuz_rs::solver::{BoolExpr, BoolVar, Solver, SolverOutcome};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Literal {
    Answer(Fact),
    Rule(RuleId),
}

#[derive(Debug)]
pub enum Probe {
    /// Values of answer variables, in answer-ID order.
    Sat(Vec<bool>),
    /// Indices into the supplied assumptions. Empty means background UNSAT.
    Unsat { assumption_indices: Vec<usize> },
}

/// A persistent, incremental solver. Each probe must use ONLY its assumptions
/// plus the model's unconditional background. In particular, do not permanently
/// assert past deductions: premise minimization must be able to remove them.
/// Mutations are only allowed through Analyzer::update_background, outside a
/// step. Model/core caches inside an implementation must be cleared on mutation.
///
/// Unselected rules must impose no restriction on answers. The usual encoding
/// is `guard => formula`. A guard may also enable auxiliary constraints such as
/// conditional equivalences. Adding a positive guard must only strengthen the
/// theory; a guard must not disable constraints belonging to another rule.
pub trait Oracle {
    fn answer_count(&self) -> usize;
    fn rule_count(&self) -> usize;
    fn probe(&mut self, assumptions: &[Literal]) -> Probe;
}

pub struct CspOracle<'a> {
    solver: Solver<'a>,
    answers: Vec<BoolVar>,
    positive_premises: Vec<BoolVar>,
    guards: Vec<BoolVar>,
    pub calls: u64,
}

impl<'a> CspOracle<'a> {
    pub fn new(mut solver: Solver<'a>, answers: Vec<BoolVar>, guards: Vec<BoolVar>) -> Self {
        for var in answers.iter().chain(&guards) {
            solver.add_prenormalize_var(var.clone());
        }
        Self {
            solver,
            positive_premises: answers.clone(),
            answers,
            guards,
            calls: 0,
        }
    }

    /// A positive assumption can select a whole group of established facts.
    /// The model must imply each answer when its premise variable is selected.
    pub fn with_positive_premises(mut self, vars: Vec<BoolVar>) -> Self {
        assert_eq!(vars.len(), self.answers.len());
        for var in &vars {
            self.solver.add_prenormalize_var(var.clone());
        }
        self.positive_premises = vars;
        self
    }

    /// Add a boolean expression as a permanent background constraint.
    /// Handles must belong to this solver. Auxiliary handles that will be used
    /// after the first solve should be prenormalized during model construction.
    /// This changes the background, not the next probe's assumptions. On an
    /// active analyzer call it only inside Analyzer::update_background.
    pub fn add_expr(&mut self, expr: BoolExpr) {
        self.solver.add_expr(expr);
    }
}

impl Oracle for CspOracle<'_> {
    fn answer_count(&self) -> usize {
        self.answers.len()
    }
    fn rule_count(&self) -> usize {
        self.guards.len()
    }

    fn probe(&mut self, assumptions: &[Literal]) -> Probe {
        let assumptions: Vec<_> = assumptions
            .iter()
            .map(|literal| match *literal {
                Literal::Answer(Fact { id, value: true }) => {
                    (self.positive_premises[id].clone(), true)
                }
                Literal::Answer(Fact { id, value: false }) => (self.answers[id].clone(), false),
                Literal::Rule(id) => (self.guards[id].clone(), true),
            })
            .collect();
        self.calls += 1;
        match self.solver.solve_with_assumptions(&assumptions) {
            SolverOutcome::Sat(model) => {
                Probe::Sat(self.answers.iter().map(|v| model.get(v)).collect())
            }
            SolverOutcome::Unsat { assumption_indices } => Probe::Unsat { assumption_indices },
        }
    }
}

pub(crate) fn facts(known: &[Option<bool>]) -> Vec<Fact> {
    known
        .iter()
        .enumerate()
        .filter_map(|(id, v)| v.map(|value| Fact { id, value }))
        .collect()
}

pub(crate) fn unknown(known: &[Option<bool>]) -> Vec<AnswerId> {
    known
        .iter()
        .enumerate()
        .filter_map(|(id, v)| v.is_none().then_some(id))
        .collect()
}
