use super::oracle::{Literal, Oracle, Probe};
use super::types::{Explanation, reasons};
use super::{AnswerId, Fact, Step};
use rand::seq::SliceRandom;
use std::ops::Range;

/// Reduce the winning proof until every remaining assumption is needed for
/// every conclusion. Removing assumptions can only shrink the set of conclusions.
pub(super) fn minimal_step(
    oracle: &mut impl Oracle,
    explanation: Explanation,
    reference: &[bool],
    unknown: &[AnswerId],
) -> Step {
    let mut assumptions = explanation.assumptions;
    let mut conclusions = consequences(oracle, &assumptions, reference, unknown, None);
    assert!(conclusions.contains(&explanation.target));
    // Search already proved that any single deletion loses the seed target.
    let mut possible: Vec<_> = conclusions
        .iter()
        .filter(|f| **f != explanation.target)
        .map(|f| f.id)
        .collect();
    if !possible.is_empty() {
        assumptions.shuffle(&mut rand::thread_rng());
        // A rejected deletion stays impossible after any later deletion.
        for i in (0..assumptions.len()).rev() {
            let removed = assumptions.remove(i);
            let remaining = consequences(oracle, &assumptions, reference, &possible, None);
            if remaining.is_empty() {
                assumptions.insert(i, removed);
            } else {
                possible = remaining.iter().map(|f| f.id).collect();
                conclusions = remaining;
            }
        }
    }
    Step {
        reasons: reasons(&assumptions),
        conclusions,
    }
}

enum Work {
    Test(Range<usize>),
    Proved(usize),
}

/// Flip several answers in one query. A SAT model refutes every flipped
/// target. A core containing one flip proves that target. For a larger core,
/// split the group so neither half contains the entire conflict. Processing
/// left to right preserves the ordinary scan's target limit.
pub(crate) fn consequences(
    oracle: &mut impl Oracle,
    assumptions: &[Literal],
    reference: &[bool],
    requested: &[AnswerId],
    limit: Option<usize>,
) -> Vec<Fact> {
    if requested.is_empty() || limit == Some(0) {
        return Vec::new();
    }
    let targets: Vec<_> = requested
        .iter()
        .map(|&id| Fact {
            id,
            value: reference[id],
        })
        .collect();
    let mut refuted = vec![false; targets.len()];
    let mut work = vec![Work::Test(0..targets.len())];
    let mut query = assumptions.to_vec();
    let mut forced = Vec::new();
    while let Some(next) = work.pop() {
        let range = match next {
            Work::Proved(i) => {
                forced.push(targets[i]);
                if limit == Some(forced.len()) {
                    break;
                }
                continue;
            }
            Work::Test(range) => range,
        };
        let indices: Vec<_> = range.clone().filter(|&i| !refuted[i]).collect();
        if indices.is_empty() {
            continue;
        }
        query.truncate(assumptions.len());
        query.extend(
            indices
                .iter()
                .map(|&i| Literal::Answer(targets[i].opposite())),
        );
        match oracle.probe(&query) {
            Probe::Sat(model) => {
                for (target, ruled_out) in
                    targets[range.end..].iter().zip(&mut refuted[range.end..])
                {
                    if model[target.id] != target.value {
                        *ruled_out = true;
                    }
                }
            }
            Probe::Unsat { assumption_indices } => {
                let mut flips = assumption_indices
                    .into_iter()
                    .filter_map(|i| i.checked_sub(assumptions.len()))
                    .map(|j| indices[j]);
                let first = flips.next().expect("the base assumptions have a model");
                let (lo, hi) = flips.fold((first, first), |(lo, hi), i| (lo.min(i), hi.max(i)));
                if lo == hi {
                    work.push(Work::Test(hi + 1..range.end));
                    work.push(Work::Proved(lo));
                    work.push(Work::Test(range.start..lo));
                } else {
                    let mid = lo + (hi - lo).div_ceil(2);
                    work.push(Work::Test(mid..range.end));
                    work.push(Work::Test(range.start..mid));
                }
            }
        }
    }
    forced.sort_unstable();
    forced
}
