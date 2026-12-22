//! The row-policy check between E5 and E6 (E5-6.1, E5-6.2): the output plan of E5 keeps, for
//! every `Scan` it reads, the policy chain E4 gave it.

mod chains;
mod drops;
mod matching;
mod recorded;
mod rename;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use menura_e5_optimize::{OptimizedPlan, RewriteRecord};
use menura_model::internal_model::{InternalModel, NormalizedName, Summary};
use menura_representations::logical_plan::PlanNode;

use crate::compile::InternalError;
use crate::stop::Stop;
use chains::{Chains, Site};
use drops::dropped_with_a_rewrite;
use matching::{folded_chain, same_site_chain};
use recorded::Recorded;

/// The plans the check of E5-6.1 compares, and what E5 recorded between them.
#[derive(Debug, Clone, Copy)]
pub(super) struct CheckedPlans<'plans> {
    /// The plan E4 built, the input of E5.
    pub(super) planned: &'plans PlanNode,
    /// The output plan of E5.
    pub(super) optimized: &'plans PlanNode,
    /// The records of the rewrites E5 considered (E5-3.8).
    pub(super) records: &'plans [RewriteRecord],
}

/// Runs `generate`, the stage E6, only once `optimized`, the output of E5, passes the check of
/// E5-6.1 against `planned`, the plan E4 built: a failure is reported before every E6 check
/// (E5-6.2).
///
/// # Errors
///
/// The `E_INTERNAL` stop of stage `E5` when the check fails; otherwise the error of `generate`.
pub(crate) fn checked_generation<T>(
    planned: &PlanNode,
    optimized: &OptimizedPlan,
    model: &InternalModel,
    generate: impl FnOnce() -> Result<T, Stop>,
) -> Result<T, Stop> {
    let plans = CheckedPlans {
        planned,
        optimized: optimized.plan(),
        records: optimized.records(),
    };
    checked(plans, model, generate)
}

/// Runs `generate` only once `plans` pass the check of E5-6.1 (E5-6.2).
///
/// # Errors
///
/// The `E_INTERNAL` stop of stage `E5` when the check fails; otherwise the error of `generate`.
fn checked<T>(
    plans: CheckedPlans<'_>,
    model: &InternalModel,
    generate: impl FnOnce() -> Result<T, Stop>,
) -> Result<T, Stop> {
    check_policy_chains(plans, model)?;
    generate()
}

/// Checks the output plan of E5 against the plan E4 built (E5-6.1).
///
/// A `Scan` is identified by its dataset and its policy chain: every `Scan` of one dataset
/// reads the same policies (E4-6.5c). A `Scan` of the output passes when its chain is the chain
/// of a `Scan` of the same dataset in the plan E4 built, node for node (1); a `Scan` of a
/// summary, when its chain is that of a `Scan` of its base with every base field mapped to the
/// summary field of the dimension with that `base` (2); and the home `Scan` of a branch an
/// E5-3.6 record names, when its chain is the `RowPolicy` alone, unchanged or so mapped, with
/// the constant `FALSE` grant (3a). Every `Scan` the output no longer reads must be in a node
/// an applied E5-3.1, E5-3.4 or E5-3.6 record names (3), and every row-policy node of the output
/// must be in the chain of a `Scan` (4).
///
/// # Errors
///
/// An [`InternalError`] of stage `E5` when the check fails (E5-6.2), which no valid input
/// produces (PLN-5.1a).
pub(super) fn check_policy_chains(
    plans: CheckedPlans<'_>,
    model: &InternalModel,
) -> Result<(), InternalError> {
    let planned = Chains::of(plans.planned);
    let output = Chains::of(plans.optimized);
    if output.orphan {
        return Err(failure("a row-policy node is directly over no Scan"));
    }
    let recorded = Recorded::of(plans.records, plans.planned, plans.optimized);
    let mut by_dataset: BTreeMap<&NormalizedName, Vec<&[&PlanNode]>> = BTreeMap::new();
    for site in planned.sites() {
        by_dataset.entry(site.dataset).or_default().push(site.chain);
    }
    for site in output.sites() {
        if !kept(&site, &by_dataset, &recorded, model) {
            return Err(failure(
                "a Scan of the optimized plan does not keep the policy chain of the plan E4 built",
            ));
        }
    }
    if !dropped_with_a_rewrite(&planned, &output, &recorded, model) {
        return Err(failure(
            "a Scan of the plan E4 built is missing with no rewrite recorded that drops it",
        ));
    }
    Ok(())
}

/// Whether `site`, of the output plan, keeps a chain of `planned`, the chains of the plan E4
/// built by dataset: (1), (2), or (3a) for the home `Scan` of a branch E5-3.6 folded.
fn kept(
    site: &Site<'_>,
    planned: &BTreeMap<&NormalizedName, Vec<&[&PlanNode]>>,
    recorded: &Recorded<'_>,
    model: &InternalModel,
) -> bool {
    let summary = summary_of(site.dataset, model);
    let base = summary.map_or(site.dataset, |summary| &summary.of);
    let folded = site.chain.first().is_some_and(|policy| {
        recorded
            .folded
            .iter()
            .any(|home| std::ptr::eq(*home, *policy))
    });
    planned.get(base).is_some_and(|chains| {
        chains.iter().any(|chain| {
            same_site_chain(chain, site.chain, summary)
                || (folded && folded_chain(chain, site.chain, summary))
        })
    })
}

/// The `E_INTERNAL` defect of the check, naming stage `E5` (E5-6.2).
fn failure(found: &str) -> InternalError {
    InternalError::new("E5", format!("row-policy check failed: {found} (E5-6.1)"))
}

/// The summary whose dataset is `dataset`, if it is one.
fn summary_of<'model>(
    dataset: &NormalizedName,
    model: &'model InternalModel,
) -> Option<&'model Summary> {
    model
        .parts()
        .summaries
        .iter()
        .find(|summary| &summary.dataset == dataset)
}
