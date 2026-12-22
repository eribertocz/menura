//! The row policies applied to the rows of the datasets a column reads (PLN-4.7).

use std::collections::{BTreeMap, BTreeSet};

use menura_contracts::normalize_unquoted_identifier;
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{Operation, PlanNode};

use super::names::written_name;

/// The applicable set of every dataset whose rows a plan reads under row policies (E4-6.13),
/// as the `RowPolicy` nodes of the plan E4 built carry it, by dataset: lineage and the audit
/// record read it there and never compute which policies apply again (PLN-4.7, PLN-6.6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ApplicableSets(BTreeMap<NormalizedName, Vec<String>>);

impl ApplicableSets {
    /// The applicable sets of the `RowPolicy` nodes of `plan`, the plan E4 built. Every
    /// `RowPolicy` of one dataset carries the same set, computed once (E4-6.13).
    pub(crate) fn of(plan: &PlanNode) -> Self {
        let mut sets = BTreeMap::new();
        collect(plan, &mut sets);
        Self(sets)
    }

    /// The applicable set of `dataset`, as declared; empty when the plan applies none.
    fn of_dataset(&self, dataset: &NormalizedName) -> &[String] {
        self.0.get(dataset).map_or(&[], Vec::as_slice)
    }
}

/// Adds the applicable set of every `RowPolicy` of `plan` to `sets`.
fn collect(plan: &PlanNode, sets: &mut BTreeMap<NormalizedName, Vec<String>>) {
    if let Operation::RowPolicy(row_policy) = plan.operation() {
        sets.entry(row_policy.dataset().clone())
            .or_insert_with(|| row_policy.policies().to_vec());
    }
    for input in plan.inputs() {
        collect(input, sets);
    }
}

/// The applicable sets (E4-6.13) of `datasets`, from `sets`. Each policy is written
/// `<dataset>.<policy>` with normalized names (E0H-1.1), ordered in CON-5 order of the
/// normalized dataset name, then of the normalized policy name (PLN-4.7).
pub(super) fn applied_policies(
    datasets: &BTreeSet<NormalizedName>,
    sets: &ApplicableSets,
) -> Vec<String> {
    let mut applied = BTreeSet::new();
    for dataset in datasets {
        for policy in sets.of_dataset(dataset) {
            let policy_name = normalized_policy_name(policy);
            let written = format!("{}.{policy_name}", written_name(dataset));
            applied.insert((dataset.clone(), policy_name, written));
        }
    }
    applied.into_iter().map(|(_, _, written)| written).collect()
}

/// The normalized name of the declared policy name `name` (E0D-1.4, E0D-1.1): a delimited
/// name without its quotes, `""` standing for `"`, and any other name in upper case.
pub(crate) fn normalized_policy_name(name: &str) -> String {
    match name
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        Some(inner) if !inner.is_empty() => inner.replace("\"\"", "\""),
        _ => normalize_unquoted_identifier(name),
    }
}
