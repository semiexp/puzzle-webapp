//! Step-dependent premise selectors for established lines of a loop rule.
use cspuz_rs::solver::{BoolVar, Solver};

use crate::explain::oracle::CspOracle;
use crate::explain::{Analyzer, Reasons, RuleId, Status};
use crate::model::StepContext;

struct Join {
    a: usize,
    b: usize,
    activation: BoolVar,
    active: bool,
}

pub struct KnownLines {
    loop_rule: RuleId,
    answer_count: usize,
    joins: Vec<Join>,
}

impl KnownLines {
    pub(super) fn build(
        solver: &mut Solver<'_>,
        answers: &[BoolVar],
        edge_ids: &[usize],
        loop_rule: RuleId,
        loop_guard: &BoolVar,
        neighbors: &[(usize, usize)],
    ) -> (Self, Vec<BoolVar>) {
        // Connect premise selectors, never the answer variables themselves.
        // An unmentioned path can then be partly used by a countermodel.
        let mut premises = answers.to_vec();
        if !neighbors.is_empty() {
            for &id in edge_ids {
                let premise = solver.bool_var();
                solver.add_expr(premise.imp(&answers[id]));
                premises[id] = premise;
            }
        }
        let joins = neighbors
            .iter()
            .map(|&(a, b)| {
                let activation = solver.bool_var();
                solver.add_prenormalize_var(activation.clone());
                // Unselected loop rule => these equivalences impose nothing.
                solver.add_expr((loop_guard & &activation).imp(premises[a].iff(&premises[b])));
                Join {
                    a,
                    b,
                    activation,
                    active: false,
                }
            })
            .collect();
        (
            Self {
                loop_rule,
                answer_count: answers.len(),
                joins,
            },
            premises,
        )
    }

    fn pending(&self, known: &[Option<bool>]) -> Vec<usize> {
        assert_eq!(known.len(), self.answer_count);
        self.joins
            .iter()
            .enumerate()
            .filter_map(|(i, join)| {
                (!join.active && known[join.a] == Some(true) && known[join.b] == Some(true))
                    .then_some(i)
            })
            .collect()
    }

    fn activate(&mut self, oracle: &mut CspOracle<'_>, pending: &[usize]) {
        for &i in pending {
            let join = &mut self.joins[i];
            oracle.add_expr(join.activation.expr());
            join.active = true;
        }
    }
}

impl StepContext for KnownLines {
    /// Synchronize only at a step boundary. No-op boundaries do not re-solve.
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
        // All newly activated equivalences are conditional on the loop guard.
        analyzer.update_rule_background(self.loop_rule, |oracle, _| self.activate(oracle, &pending))
    }

    /// For independent certificate replay, which owns its Oracle directly.
    /// The caller must freeze this background for the entire step being checked.
    fn replay_update(&mut self, oracle: &mut CspOracle<'_>, known: &[Option<bool>]) {
        let pending = self.pending(known);
        self.activate(oracle, &pending);
    }

    /// Expand a representative to its established line in answer-ID space.
    /// This changes display data only, after MUS and closure have finished.
    fn describe(&self, reasons: &mut Reasons) {
        assert!(
            reasons.paths.is_empty(),
            "describe expects raw engine reasons"
        );
        if !reasons.rules.contains(&self.loop_rule) {
            return;
        }
        let mut adjacent = vec![Vec::new(); self.answer_count];
        for join in self.joins.iter().filter(|join| join.active) {
            adjacent[join.a].push(join.b);
            adjacent[join.b].push(join.a);
        }
        let mut seen = vec![false; self.answer_count];
        let mut expanded = Vec::new();
        for &start in &reasons.known {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut component = vec![start];
            let mut i = 0;
            while i < component.len() {
                for &v in &adjacent[component[i]] {
                    if !seen[v] {
                        seen[v] = true;
                        component.push(v);
                    }
                }
                i += 1;
            }
            // The viewer accepts any order. Keep the actual MUS representative
            // first so certificate replay can reconstruct the exact assumption
            // even when testing removal of the loop guard itself.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explain::oracle::{Literal, Oracle, Probe};
    use crate::explain::{Fact, Rule, SearchOptions};

    #[test]
    fn only_known_true_pairs_activate_and_display_keeps_the_actual_representative() {
        let mut solver = Solver::new();
        let edges: Vec<_> = solver.bool_var_1d(5).into_iter().collect();
        let guard = solver.bool_var();
        let (mut context, premises) = KnownLines::build(
            &mut solver,
            &edges,
            &[0, 1, 2, 3, 4],
            0,
            &guard,
            &[(0, 1), (1, 2), (2, 3), (3, 4)],
        );
        let oracle = CspOracle::new(solver, edges, vec![guard]).with_positive_premises(premises);
        let initial = [
            Fact { id: 0, value: true },
            Fact { id: 1, value: true },
            Fact {
                id: 2,
                value: false,
            },
            Fact { id: 4, value: true },
        ];
        let analyzer = Analyzer::new(
            oracle,
            vec![Rule {
                weight: 1,
                scope: (0..5).collect(),
            }],
            &initial,
            SearchOptions::default(),
        )
        .unwrap();
        let analyzer = context.update(analyzer).unwrap();
        assert_eq!(analyzer.background_revision(), 1);
        let analyzer = context.update(analyzer).unwrap();
        assert_eq!(analyzer.background_revision(), 1); // no redundant background update
        assert_eq!(context.joins.iter().filter(|j| j.active).count(), 1);
        let _analyzer = analyzer
            .update_background(|oracle, _| {
                let lit = |id, value| Literal::Answer(Fact { id, value });
                assert!(matches!(
                    oracle.probe(&[Literal::Rule(0), lit(0, true), lit(1, false)]),
                    Probe::Unsat { .. }
                ));
                assert!(matches!(
                    oracle.probe(&[
                        Literal::Rule(0),
                        lit(0, true),
                        lit(2, false),
                        lit(3, false),
                        lit(4, true)
                    ]),
                    Probe::Sat(_)
                ));
            })
            .unwrap();
        let mut reasons = Reasons {
            rules: vec![0],
            known: vec![1, 2],
            paths: vec![],
        };
        context.describe(&mut reasons);
        assert_eq!(reasons.known, vec![0, 1, 2]);
        assert_eq!(reasons.paths, vec![vec![1, 0]]);
        let mut local = Reasons {
            rules: vec![],
            known: vec![1, 2],
            paths: vec![],
        };
        context.describe(&mut local);
        assert_eq!(local.known, vec![1, 2]);
        assert!(local.paths.is_empty());
    }
}
