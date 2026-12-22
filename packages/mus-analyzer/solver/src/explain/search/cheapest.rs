//! Recognize a winning single rule with no premises using the cost lower bound.
use super::{BATCH_SIZE, Pool, Position, sorted_unique};
use crate::explain::oracle::{Literal, Oracle};
use crate::explain::types::Explanation;
use crate::explain::{AnswerId, Fact, Rule, RuleId};

pub(super) struct Cheapest {
    rules: Vec<BareRule>,
}

struct BareRule {
    id: RuleId,
    local: Vec<AnswerId>,
    // A pair can expose a target outside the singleton's own search scope.
    reachable: Vec<AnswerId>,
    forced: Option<Vec<Fact>>,
}

impl Cheapest {
    pub(super) fn new(rules: &[Rule], pools: &[Pool]) -> Self {
        let min = rules.iter().map(|r| r.weight).min().unwrap_or(0);
        if min == 0 || pools.is_empty() {
            return Self { rules: Vec::new() };
        }
        let mut reachable = vec![Vec::new(); rules.len()];
        for pool in pools {
            for &id in &pool.selected {
                if rules[id].weight == min {
                    reachable[id].extend_from_slice(&pool.scope);
                }
            }
        }
        let mut entries = Vec::new();
        for (id, reach) in reachable.into_iter().enumerate() {
            if !reach.is_empty() {
                entries.push(BareRule {
                    id,
                    local: sorted_unique(rules[id].scope.iter().copied()),
                    reachable: sorted_unique(reach),
                    forced: None,
                });
            }
        }
        entries.sort_by_key(|entry| (entry.local.len(), entry.id));
        Self { rules: entries }
    }

    pub(super) fn invalidate(&mut self, changed: Option<RuleId>) {
        for entry in &mut self.rules {
            if changed.is_none_or(|id| entry.id == id) {
                entry.forced = None;
            }
        }
    }

    /// Compute each rule's premise-free consequences once. Counterexamples
    /// obtained with the whole block selected serve every member of the block.
    fn prepare(block: &mut [BareRule], position: &mut Position<'_, impl Oracle>) {
        let mut pending: Vec<_> = block.iter_mut().filter(|e| e.forced.is_none()).collect();
        if pending.is_empty() {
            return;
        }
        let guards: Vec<_> = pending
            .iter()
            .map(|entry| Literal::Rule(entry.id))
            .collect();
        let union = sorted_unique(
            pending
                .iter()
                .flat_map(|entry| entry.reachable.iter().copied()),
        );
        let possible = position.forced(&guards, &union, None);
        if pending.len() == 1 {
            pending[0].forced = Some(possible);
            return;
        }
        for entry in pending {
            let ids: Vec<_> = possible
                .iter()
                .map(|f| f.id)
                .filter(|id| entry.reachable.binary_search(id).is_ok())
                .collect();
            entry.forced = Some(position.forced(&[Literal::Rule(entry.id)], &ids, None));
        }
    }

    /// Called only after all known premises together, without any rule, gave no
    /// target. At the minimum positive rule weight the only possible proof is
    /// one minimum-weight rule without premises. Visit them in tie-break order.
    pub(super) fn winner(
        &mut self,
        position: &mut Position<'_, impl Oracle>,
    ) -> Option<Explanation> {
        for block in self.rules.chunks_mut(BATCH_SIZE) {
            Self::prepare(block, position);
            for entry in block {
                let forced = entry.forced.as_ref().unwrap();
                if !forced.iter().any(|f| position.known[f.id].is_none()) {
                    continue;
                }
                // Verify that the ordinary singleton scan actually reaches a
                // bare target within its quota. If this first viable competitor
                // is ambiguous, fall back instead of skipping to a later rule.
                let target = if entry.local.iter().all(|&id| position.known[id].is_none()) {
                    let mut local: Vec<_> = forced
                        .iter()
                        .filter(|f| entry.local.binary_search(&f.id).is_ok())
                        .copied()
                        .collect();
                    if local.len() > position.limit {
                        local.select_nth_unstable_by_key(position.limit, |f| {
                            position.target_priority[f.id]
                        });
                        local.truncate(position.limit);
                    }
                    local.into_iter().min()
                } else {
                    let pool = position.assumptions(&[entry.id], &entry.local);
                    position
                        .forced(&pool, &entry.local, Some(position.limit))
                        .into_iter()
                        .find(|f| forced.binary_search(f).is_ok())
                };
                return target.map(|target| Explanation {
                    target,
                    assumptions: vec![Literal::Rule(entry.id)],
                });
            }
        }
        None
    }
}
