//! Start reading here: new -> find explanation -> all consequences -> commit.
mod consequences;
mod mus;
pub mod oracle;
mod search;
mod types;

use oracle::{Literal, Oracle, Probe, facts, unknown};
pub use types::{Analysis, AnswerId, Fact, Reasons, Rule, RuleId, SearchOptions, Status, Step};

pub struct Analyzer<O> {
    oracle: O,
    rules: Vec<Rule>,
    options: SearchOptions,
    search: search::Search,
    known: Vec<Option<bool>>,
    reference: Vec<bool>,
    status: Option<Status>,
    conflict: Option<Reasons>,
    steps: Vec<Step>,
    background_revision: u64,
}

impl<O: Oracle> Analyzer<O> {
    /// Takes one model, not an initial backbone or one core per answer.
    /// `initial` may be any consistent partial state, including user assumptions.
    /// A duplicate ID or invalid model metadata is an API error. A well-formed
    /// but unsatisfiable puzzle/state produces status Unsatisfiable and a conflict.
    pub fn new(
        mut oracle: O,
        rules: Vec<Rule>,
        initial: &[Fact],
        options: SearchOptions,
    ) -> Result<Self, String> {
        let n = oracle.answer_count();
        if rules.len() != oracle.rule_count() {
            return Err("rule/guard count mismatch".into());
        }
        if options.targets_per_pool == 0 {
            return Err("targets_per_pool must be positive".into());
        }
        for (id, rule) in rules.iter().enumerate() {
            if rule.scope.iter().any(|&v| v >= n) {
                return Err(format!("rule {id}: invalid scope answer ID"));
            }
        }
        let mut known = vec![None; n];
        for &fact in initial {
            if fact.id >= n {
                return Err(format!("invalid initial answer ID {}", fact.id));
            }
            if known[fact.id].replace(fact.value).is_some() {
                return Err(format!("duplicate initial answer ID {}", fact.id));
            }
        }
        let all: Vec<_> = (0..rules.len()).collect();
        let mut assumptions: Vec<_> = all.iter().copied().map(Literal::Rule).collect();
        assumptions.extend(initial.iter().copied().map(Literal::Answer));
        let (reference, status, conflict) = match oracle.probe(&assumptions) {
            Probe::Sat(model) => (model, None, None),
            Probe::Unsat { .. } => {
                let candidates = search::candidates(&rules, &all, facts(&known));
                let core = mus::shrink_proved(&mut oracle, &[], candidates);
                (
                    Vec::new(),
                    Some(Status::Unsatisfiable),
                    Some(types::reasons(&core)),
                )
            }
        };
        let search = search::Search::new(&rules, n, &options);
        Ok(Self {
            oracle,
            rules,
            options,
            search,
            known,
            reference,
            status,
            conflict,
            steps: Vec::new(),
            background_revision: 0,
        })
    }

    pub fn known(&self) -> &[Option<bool>] {
        &self.known
    }
    pub fn status(&self) -> Option<Status> {
        self.status
    }
    pub fn conflict(&self) -> Option<&Reasons> {
        self.conflict.as_ref()
    }
    pub fn oracle(&self) -> &O {
        &self.oracle
    }

    /// Changes on every successful update. External caches can use this as
    /// the conservative invalidation key for the entire background.
    pub fn background_revision(&self) -> u64 {
        self.background_revision
    }

    /// Append background constraints BETWEEN steps, then acquire a fresh model.
    /// The callback may use backend-specific operations; it must not change the
    /// answer/rule ID mappings. The caller is responsible for preserving the
    /// valid completions of `known`. We check consistency, not logical entailment.
    /// Never assert every known answer here: those are removable MUS premises.
    ///
    /// Consumes self deliberately: an invalid update cannot be rolled back in
    /// an incremental solver, so Err must not leave a usable stale Analyzer.
    /// No callback can run during minimization or closure. Auxiliary variables
    /// and clauses are not part of the serialized trace; its adapter must replay
    /// updates from the same initial state when checking an old proof.
    pub fn update_background(
        self,
        update: impl FnOnce(&mut O, &[Option<bool>]),
    ) -> Result<Self, String> {
        self.update_scoped(None, update)
    }

    /// A guarded update must preserve SAT for every query omitting this guard,
    /// including queries using positive premise selectors.
    pub(crate) fn update_rule_background(
        self,
        guard: RuleId,
        update: impl FnOnce(&mut O, &[Option<bool>]),
    ) -> Result<Self, String> {
        self.update_scoped(Some(guard), update)
    }

    fn update_scoped(
        mut self,
        changed: Option<RuleId>,
        update: impl FnOnce(&mut O, &[Option<bool>]),
    ) -> Result<Self, String> {
        if self.status == Some(Status::Unsatisfiable) {
            return Err("cannot update an unsatisfiable analyzer".into());
        }
        update(&mut self.oracle, &self.known);
        if self.oracle.answer_count() != self.known.len()
            || self.oracle.rule_count() != self.rules.len()
        {
            return Err("background update changed answer/rule counts".into());
        }
        let mut assumptions: Vec<_> = (0..self.rules.len()).map(Literal::Rule).collect();
        assumptions.extend(facts(&self.known).into_iter().map(Literal::Answer));
        self.reference = match self.oracle.probe(&assumptions) {
            Probe::Sat(model) => model,
            Probe::Unsat { .. } => {
                return Err("background update contradicts the rules or known answers".into());
            }
        };
        self.search.invalidate(changed);
        self.background_revision += 1;
        // An old 'no more consequences' result belongs to the previous revision.
        self.status = self
            .known
            .iter()
            .all(Option::is_some)
            .then_some(Status::Solved);
        Ok(self)
    }

    /// Finds and commits exactly one batch. None means analysis is complete,
    /// including the case of a partial backbone in a multiple-solution puzzle.
    pub fn next_step(&mut self) -> Option<Step> {
        if self.status.is_some() {
            return None;
        }
        let requested = unknown(&self.known);
        if requested.is_empty() {
            self.status = Some(Status::Solved);
            return None;
        }
        let Some(explanation) = self.search.find(
            &mut self.oracle,
            &self.rules,
            &self.known,
            &self.reference,
            &self.options,
            &mut rand::thread_rng(),
        ) else {
            self.status = Some(Status::Multiple);
            return None;
        };
        let step =
            consequences::minimal_step(&mut self.oracle, explanation, &self.reference, &requested);
        // No conclusion was available to another conclusion in the same batch.
        for fact in &step.conclusions {
            self.known[fact.id] = Some(fact.value);
        }
        self.steps.push(step.clone());
        if self.known.iter().all(Option::is_some) {
            self.status = Some(Status::Solved);
        }
        Some(step)
    }

    /// Includes steps already returned by next_step. With a nonempty initial
    /// state this is a continuation: reasons may reference those initial facts.
    /// The legacy JSON viewer expects a trace starting from the empty state.
    pub fn finish(mut self) -> Analysis {
        while self.next_step().is_some() {}
        Analysis {
            status: self.status.unwrap(),
            steps: self.steps,
            conflict: self.conflict,
        }
    }
}

#[cfg(test)]
mod tests;
