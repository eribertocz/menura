//! The explanation of the compiled plan: the entries every stage recorded, in step order
//! (PLN-7, PLN-7.1).

use std::collections::BTreeSet;

use menura_contracts::types::common::{Decision, Step};
use menura_model::explanation::ExplanationEntry;

/// The explanation of the stage entries `entries`, given in the order the stages ran, and of
/// the `RNK-6.5` decisions `rankings`, the last decisions of E4 (PLN-7.3): ordered by `step`
/// (`E0` first), then in emission order, each entry written once for its `code` and `subject`
/// (PLN-7.1).
pub(crate) fn assemble(entries: &[ExplanationEntry], rankings: &[Decision]) -> Vec<Decision> {
    let mut ordered: Vec<&ExplanationEntry> = entries.iter().collect();
    ordered.sort_by_key(|entry| entry.step as u8);
    let mut decisions: Vec<Decision> = ordered.iter().map(|entry| entry.to_decision()).collect();
    let after_plan = decisions
        .iter()
        .position(|decision| decision.step as u8 > Step::E4 as u8)
        .unwrap_or(decisions.len());
    decisions.splice(after_plan..after_plan, rankings.iter().cloned());
    let mut written: BTreeSet<(Option<String>, Option<String>)> = BTreeSet::new();
    decisions.retain(|decision| written.insert((decision.code.clone(), decision.subject.clone())));
    decisions
}
