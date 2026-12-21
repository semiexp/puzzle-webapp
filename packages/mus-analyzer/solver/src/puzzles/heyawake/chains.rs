//! A known diagonal black barrier is one premise of white connectivity.
//! Only premise selectors are joined; answer variables remain independent.
use crate::explain::oracle::CspOracle;
use crate::explain::{Analyzer, Reasons, Status};
use crate::model::{ModelBuilder, StepContext};
use cspuz_rs::solver::{BoolVar, Solver};

struct Join {
    a: usize,
    b: usize,
    activation: BoolVar,
    active: bool,
}

pub(super) struct BlackChains {
    rule: usize,
    count: usize,
    joins: Vec<Join>,
}

impl BlackChains {
    pub(super) fn build(
        model: &mut ModelBuilder,
        h: usize,
        w: usize,
        rule: usize,
    ) -> (Self, Vec<BoolVar>) {
        let premises: Vec<_> = model
            .answers
            .iter()
            .map(|answer| {
                let premise = model.solver.bool_var();
                model.solver.add_expr(premise.imp(answer));
                premise
            })
            .collect();
        let mut joins = Vec::new();
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                for (a, b) in [
                    (y * w + x, (y + 1) * w + x + 1),
                    (y * w + x + 1, (y + 1) * w + x),
                ] {
                    joins.push(Self::join(
                        &mut model.solver,
                        &premises,
                        &model.guards[rule],
                        a,
                        b,
                    ));
                }
            }
        }
        (
            Self {
                rule,
                count: h * w,
                joins,
            },
            premises,
        )
    }

    fn join(
        solver: &mut Solver<'_>,
        premises: &[BoolVar],
        guard: &BoolVar,
        a: usize,
        b: usize,
    ) -> Join {
        let activation = solver.bool_var();
        solver.add_prenormalize_var(activation.clone());
        solver.add_expr((guard & &activation).imp(premises[a].iff(&premises[b])));
        Join {
            a,
            b,
            activation,
            active: false,
        }
    }

    fn pending(&self, known: &[Option<bool>]) -> Vec<usize> {
        assert_eq!(known.len(), self.count);
        self.joins
            .iter()
            .enumerate()
            .filter_map(|(i, j)| {
                (!j.active && known[j.a] == Some(true) && known[j.b] == Some(true)).then_some(i)
            })
            .collect()
    }

    fn activate(&mut self, oracle: &mut CspOracle<'_>, pending: &[usize]) {
        for &i in pending {
            oracle.add_expr(self.joins[i].activation.expr());
            self.joins[i].active = true;
        }
    }
}

impl StepContext for BlackChains {
    fn update<'a>(
        &mut self,
        analyzer: Analyzer<CspOracle<'a>>,
    ) -> Result<Analyzer<CspOracle<'a>>, String> {
        if matches!(
            analyzer.status(),
            Some(Status::Unsatisfiable | Status::Solved)
        ) {
            return Ok(analyzer);
        }
        let pending = self.pending(analyzer.known());
        if pending.is_empty() {
            return Ok(analyzer);
        }
        // Omitting this guard still leaves every premise independent, so only
        // pools containing the connectivity rule need to be invalidated.
        analyzer.update_rule_background(self.rule, |oracle, _| self.activate(oracle, &pending))
    }

    fn replay_update(&mut self, oracle: &mut CspOracle<'_>, known: &[Option<bool>]) {
        self.activate(oracle, &self.pending(known));
    }

    fn describe(&self, reasons: &mut Reasons) {
        assert!(reasons.paths.is_empty());
        if !reasons.rules.contains(&self.rule) {
            return;
        }
        let mut neighbors = vec![Vec::new(); self.count];
        for j in self.joins.iter().filter(|j| j.active) {
            neighbors[j.a].push(j.b);
            neighbors[j.b].push(j.a);
        }
        let mut seen = vec![false; self.count];
        let mut expanded = Vec::new();
        for &start in &reasons.known {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut component = vec![start];
            let mut i = 0;
            while i < component.len() {
                for &v in &neighbors[component[i]] {
                    if !seen[v] {
                        seen[v] = true;
                        component.push(v);
                    }
                }
                i += 1;
            }
            // Retain the actual selected representative for proof replay.
            component[1..].sort_unstable();
            expanded.extend_from_slice(&component);
            if component.len() > 1 {
                reasons.paths.push(component);
            }
        }
        expanded.sort_unstable();
        reasons.known = expanded;
        reasons.paths.sort_unstable();
    }
}
