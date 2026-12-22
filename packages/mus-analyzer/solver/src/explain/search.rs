//! Search the background, local rules and adjacent pairs. Fall back to all
//! rules only when none of these pools has a move.
mod cheapest;

use super::consequences::consequences;
use super::mus::shrink_proved;
use super::oracle::{Literal, Oracle};
use super::types::Explanation;
use super::{AnswerId, Fact, Rule, RuleId, SearchOptions};
use cheapest::Cheapest;
use rand::Rng;
use rand::seq::SliceRandom;
use std::cmp::Reverse;
use std::collections::BTreeMap;

const MAX_PAIR_SCOPE: usize = 8;
// Batching only shares counterexamples. It never caps the number of competitors.
const BATCH_SIZE: usize = 8;

fn sorted_unique(ids: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let mut ids: Vec<_> = ids.into_iter().collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

pub(super) fn candidates(
    rules: &[Rule],
    selected: &[RuleId],
    facts: impl IntoIterator<Item = Fact>,
) -> Vec<Literal> {
    let mut literals: Vec<_> = selected.iter().copied().map(Literal::Rule).collect();
    literals.extend(facts.into_iter().map(Literal::Answer));
    // Try expensive assumptions first, and premises before equally costly rules.
    literals.sort_by_key(|lit| match *lit {
        Literal::Rule(id) => (Reverse(rules[id].weight), 1, id),
        Literal::Answer(f) => (Reverse(1), 0, f.id),
    });
    literals
}

type Rank = (u64, usize, Vec<RuleId>, AnswerId);

struct Candidate {
    rank: Rank,
    proof: Explanation,
}

impl Candidate {
    fn new(proof: Explanation, rules: &[Rule]) -> Self {
        let ids = proof.reasons().rules;
        let scope = sorted_unique(ids.iter().flat_map(|&id| rules[id].scope.iter().copied()));
        Self {
            rank: (proof.cost(rules), scope.len(), ids, proof.target.id),
            proof,
        }
    }
}

/// All SAT queries for one step see this same background and partial board.
struct Position<'a, O> {
    oracle: &'a mut O,
    rules: &'a [Rule],
    known: &'a [Option<bool>],
    reference: &'a [bool],
    target_priority: Vec<usize>,
    limit: usize,
}

impl<O: Oracle> Position<'_, O> {
    fn assumptions(&self, selected: &[RuleId], scope: &[AnswerId]) -> Vec<Literal> {
        let facts = scope
            .iter()
            .filter_map(|&id| self.known[id].map(|value| Fact { id, value }));
        candidates(self.rules, selected, facts)
    }

    fn forced(
        &mut self,
        assumptions: &[Literal],
        scope: &[AnswerId],
        limit: Option<usize>,
    ) -> Vec<Fact> {
        let mut unknown: Vec<_> = scope
            .iter()
            .copied()
            .filter(|&id| self.known[id].is_none())
            .collect();
        if limit.is_some_and(|n| n < unknown.len()) {
            unknown.sort_unstable_by_key(|&id| self.target_priority[id]);
        }
        consequences(self.oracle, assumptions, self.reference, &unknown, limit)
    }

    fn examine(
        &mut self,
        selected: &[RuleId],
        scope: &[AnswerId],
        possible: Option<&[Fact]>,
    ) -> Option<Candidate> {
        let assumptions = self.assumptions(selected, scope);
        let targets = match possible {
            Some(upper_bound) => {
                let ids: Vec<_> = upper_bound
                    .iter()
                    .map(|f| f.id)
                    .filter(|id| scope.binary_search(id).is_ok())
                    .collect();
                self.forced(&assumptions, &ids, Some(self.limit))
            }
            None => self.forced(&assumptions, scope, Some(self.limit)),
        };
        targets
            .into_iter()
            .map(|target| {
                let proof = shrink_proved(
                    self.oracle,
                    &[Literal::Answer(target.opposite())],
                    assumptions.clone(),
                );
                Candidate::new(
                    Explanation {
                        target,
                        assumptions: proof,
                    },
                    self.rules,
                )
            })
            .min_by(|a, b| a.rank.cmp(&b.rank))
    }
}

struct Pool {
    selected: Vec<RuleId>,
    scope: Vec<AnswerId>,
    shared: Vec<AnswerId>,
    evaluated_at: Option<usize>,
    best: Option<Candidate>,
}

impl Pool {
    fn new(selected: Vec<RuleId>, scope: Vec<AnswerId>, shared: Vec<AnswerId>) -> Self {
        Self {
            selected,
            scope,
            shared,
            evaluated_at: None,
            best: None,
        }
    }

    fn needs_evaluation(&mut self, known: &[Option<bool>]) -> bool {
        // A pair retires permanently when all its shared answers are known.
        if !self.shared.is_empty() && self.shared.iter().all(|&id| known[id].is_some()) {
            self.best = None;
            return false;
        }
        // Known facts only grow. Equal counts in this scope mean identical facts.
        let count = self.scope.iter().filter(|&&id| known[id].is_some()).count();
        self.evaluated_at.replace(count) != Some(count)
    }

    fn refresh(block: &mut [Pool], position: &mut Position<'_, impl Oracle>) {
        let mut pending = Vec::new();
        for pool in block {
            if pool.needs_evaluation(position.known) {
                pending.push(pool);
            }
        }
        // Every model of the union is a model of each member. A target which
        // differs in such a model can be ruled out for the whole block.
        let possible =
            if pending.len() > 1 && pending.iter().all(|p| p.scope.len() <= 2 * MAX_PAIR_SCOPE) {
                let guards = sorted_unique(pending.iter().flat_map(|p| p.selected.iter().copied()));
                let scope = sorted_unique(pending.iter().flat_map(|p| p.scope.iter().copied()));
                let assumptions = position.assumptions(&guards, &scope);
                Some(position.forced(&assumptions, &scope, None))
            } else {
                None
            };
        for pool in pending {
            pool.best = position.examine(&pool.selected, &pool.scope, possible.as_deref());
        }
    }
}

pub(super) struct Search {
    pools: Vec<Pool>,
    cheapest: Cheapest,
    all_answers: Vec<AnswerId>,
}

impl Search {
    pub(super) fn new(rules: &[Rule], n: usize, options: &SearchOptions) -> Self {
        let mut pools = Vec::new();
        let mut earlier = vec![Vec::<RuleId>::new(); n];
        if options.scan_single_rules {
            for (id, rule) in rules.iter().enumerate() {
                let scope = sorted_unique(rule.scope.iter().copied());
                pools.push(Pool::new(vec![id], scope.clone(), Vec::new()));
                if rule.scope.len() > MAX_PAIR_SCOPE {
                    continue;
                }
                let mut pairs = BTreeMap::<RuleId, Vec<AnswerId>>::new();
                for &v in &scope {
                    for &other in &earlier[v] {
                        pairs.entry(other).or_default().push(v);
                    }
                    earlier[v].push(id);
                }
                for (other, shared) in pairs {
                    let union = sorted_unique(scope.iter().chain(&rules[other].scope).copied());
                    pools.push(Pool::new(vec![other, id], union, shared));
                }
            }
        }
        let cheapest = Cheapest::new(rules, &pools);
        Self {
            pools,
            cheapest,
            all_answers: (0..n).collect(),
        }
    }

    pub(super) fn invalidate(&mut self, changed_rule: Option<RuleId>) {
        self.cheapest.invalidate(changed_rule);
        for pool in &mut self.pools {
            if changed_rule.is_none_or(|id| pool.selected.contains(&id)) {
                pool.evaluated_at = None;
            }
        }
    }

    pub(super) fn find(
        &mut self,
        oracle: &mut impl Oracle,
        rules: &[Rule],
        known: &[Option<bool>],
        reference: &[bool],
        options: &SearchOptions,
        rng: &mut impl Rng,
    ) -> Option<Explanation> {
        // Use the same draw for a singleton whether the fast path or the
        // ordinary scan examines it, including after a batch prefilter.
        let mut target_priority: Vec<_> = (0..known.len()).collect();
        target_priority.shuffle(rng);
        let mut position = Position {
            oracle,
            rules,
            known,
            reference,
            target_priority,
            limit: options.targets_per_pool,
        };
        let background = position.examine(&[], &self.all_answers, None);
        if background.is_none()
            && let Some(proof) = self.cheapest.winner(&mut position)
        {
            return Some(proof);
        }
        for block in self.pools.chunks_mut(BATCH_SIZE) {
            Pool::refresh(block, &mut position);
        }
        let best = background
            .iter()
            .chain(self.pools.iter().filter_map(|pool| pool.best.as_ref()))
            .min_by(|a, b| a.rank.cmp(&b.rank));
        if let Some(best) = best {
            return Some(best.proof.clone());
        }
        let all: Vec<_> = (0..rules.len()).collect();
        position
            .examine(&all, &self.all_answers, None)
            .map(|c| c.proof)
    }
}
