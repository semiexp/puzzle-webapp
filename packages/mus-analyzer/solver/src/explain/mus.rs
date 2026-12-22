//! Deletion-based MUS over ordinary assumption literals, with a fixed background.
use super::oracle::{Literal, Oracle, Probe};

fn core(
    oracle: &mut impl Oracle,
    fixed: &[Literal],
    candidates: &[Literal],
) -> Option<Vec<Literal>> {
    let mut assumptions = fixed.to_vec();
    assumptions.extend_from_slice(candidates);
    match oracle.probe(&assumptions) {
        Probe::Sat(_) => None,
        Probe::Unsat { assumption_indices } => Some(
            candidates
                .iter()
                .enumerate()
                .filter(|(i, _)| assumption_indices.contains(&(fixed.len() + i)))
                .map(|(_, &literal)| literal)
                .collect(),
        ),
    }
}

/// Inclusion-minimal subset of a set already proved UNSAT with `fixed`.
/// `fixed` (usually the opposite conclusion) is never removed. The Oracle's
/// background must stay unchanged throughout this call and subsequent closure.
/// Input order is deletion priority; this does not optimize total weight exactly.
pub(crate) fn shrink_proved(
    oracle: &mut impl Oracle,
    fixed: &[Literal],
    mut candidates: Vec<Literal>,
) -> Vec<Literal> {
    let mut i = 0;
    while i < candidates.len() {
        let mut trial = candidates.clone();
        trial.remove(i);
        if let Some(smaller) = core(oracle, fixed, &trial) {
            candidates = smaller;
        } else {
            i += 1;
        }
    }
    // Earlier indispensable literals cannot disappear from a later sound core.
    candidates
}
