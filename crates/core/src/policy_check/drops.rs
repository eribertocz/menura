//! Condition (3) of E5-6.1: every `Scan` of the plan E4 built that the output plan no longer
//! reads was dropped by a rewrite E5 recorded, with its whole policy chain.

use std::collections::{BTreeMap, BTreeSet};

use menura_model::internal_model::{InternalModel, NormalizedName};
use menura_representations::logical_plan::PlanNode;

use super::chains::Chains;
use super::recorded::Recorded;
use super::summary_of;

/// Whether each `Scan` of `planned`, the chains of the plan E4 built, that `output`, the chains
/// of the output plan, no longer reads is inside a node `recorded` says a rewrite dropped (3).
///
/// A `Scan` is identified by its dataset, as in (1): `Scan` nodes of one dataset read the same
/// chain (E4-6.5c). A `Scan` of a summary reads its base. So for each dataset, the `Scan` nodes
/// the output plan no longer reads must be at most those of the dropped nodes. Their chain went
/// with them, since a chain is never found without its `Scan` (4).
pub(super) fn dropped_with_a_rewrite(
    planned: &Chains<'_>,
    output: &Chains<'_>,
    recorded: &Recorded<'_>,
    model: &InternalModel,
) -> bool {
    let mut missing: BTreeMap<&NormalizedName, usize> = BTreeMap::new();
    for site in planned.sites() {
        let count = missing.entry(site.dataset).or_default();
        *count = count.saturating_add(1);
    }
    for site in output.sites() {
        let base = summary_of(site.dataset, model).map_or(site.dataset, |summary| &summary.of);
        if let Some(count) = missing.get_mut(base) {
            *count = count.saturating_sub(1);
        }
    }
    missing.retain(|_, count| *count > 0);
    if missing.is_empty() {
        return true;
    }
    let dropped = dropped_scans(recorded);
    missing.iter().all(|(dataset, count)| {
        let allowed = planned
            .sites()
            .filter(|site| site.dataset == *dataset)
            .filter(|site| dropped.contains(&std::ptr::from_ref(site.scan)))
            .count();
        *count <= allowed
    })
}

/// Every `Scan` outside a row-policy node in the nodes `recorded` says a rewrite dropped, each
/// once, by its address in the plan E4 built.
fn dropped_scans(recorded: &Recorded<'_>) -> BTreeSet<*const PlanNode> {
    recorded
        .dropped
        .iter()
        .flat_map(|node| {
            Chains::of(node)
                .sites()
                .map(|site| std::ptr::from_ref(site.scan))
                .collect::<Vec<_>>()
        })
        .collect()
}
