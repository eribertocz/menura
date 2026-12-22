//! The row-policy check between E5 and E6 (E5-6.1, E5-6.2): the output plan of E5 keeps, for
//! every `Scan` it reads, the policy chain E4 gave it.

mod chains;
mod rename;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use menura_model::expression::{BinaryOperator, Expression, Literal};
use menura_model::internal_model::{InternalModel, NormalizedName, Summary};
use menura_representations::logical_plan::{JoinCondition, Operation, PlanNode};
use menura_representations::names::ColumnName;

use crate::compile::InternalError;
use crate::stop::Stop;
use chains::{Chains, Site, same_chain, same_node};
use rename::rename_references;

/// Runs `generate`, the stage E6, only once `optimized`, the output of E5, passes the check of
/// E5-6.1 against `planned`: a failure is reported before every E6 check (E5-6.2).
///
/// # Errors
///
/// The `E_INTERNAL` stop of stage `E5` when the check fails; otherwise the error of `generate`.
pub(crate) fn checked_generation<T>(
    planned: &PlanNode,
    optimized: &PlanNode,
    model: &InternalModel,
    generate: impl FnOnce() -> Result<T, Stop>,
) -> Result<T, Stop> {
    check_policy_chains(planned, optimized, model)?;
    generate()
}

/// Checks the output plan `optimized` of E5 against `planned`, the plan E4 gave it (E5-6.1).
///
/// A `Scan` is identified by its dataset and its policy chain: every `Scan` of one dataset
/// reads the same policies, so a `Scan` of the output passes when its chain is the chain of a
/// `Scan` of the same dataset in `planned`, node for node (1); a `Scan` of a summary, when its
/// chain is that of a `Scan` of its base with every base field mapped to the summary field of
/// the dimension with that `base` (2); and the home `Scan` of a branch E5-3.6 folded, when its
/// chain is the `RowPolicy` alone, unchanged, with the constant `FALSE` grant (3a). Every
/// row-policy node of the output must be in the chain of a `Scan` (4). A `Scan` of `planned`
/// that the output no longer has went with its whole chain, since a chain is never found
/// without its `Scan` (3).
///
/// # Errors
///
/// An [`InternalError`] of stage `E5` when the check fails (E5-6.2), which no valid input
/// produces (PLN-5.1a).
pub(crate) fn check_policy_chains(
    planned: &PlanNode,
    optimized: &PlanNode,
    model: &InternalModel,
) -> Result<(), InternalError> {
    let planned = Chains::of(planned);
    let output = Chains::of(optimized);
    if output.orphan {
        return Err(failure("a row-policy node is directly over no Scan"));
    }
    let mut by_dataset: BTreeMap<&NormalizedName, Vec<&[&PlanNode]>> = BTreeMap::new();
    for site in planned.sites() {
        by_dataset.entry(site.dataset).or_default().push(site.chain);
    }
    let chains_of =
        |dataset: &NormalizedName| by_dataset.get(dataset).map_or(&[][..], Vec::as_slice);
    for site in output.sites() {
        let kept = match summary_of(site.dataset, model) {
            Some(summary) => chains_of(&summary.of)
                .iter()
                .any(|base| same_mapped_chain(base, site.chain, summary)),
            None => chains_of(site.dataset)
                .iter()
                .any(|chain| same_chain(chain, site.chain) || is_folded(chain, &site)),
        };
        if !kept {
            return Err(failure(
                "a Scan of the optimized plan does not keep the policy chain of the plan E4 built",
            ));
        }
    }
    Ok(())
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

/// Whether `site`, of the output, is the home `Scan` of a branch E5-3.6 folded, whose planned
/// chain was `planned` (E5-6.1 (3a)): its chain is the planned `RowPolicy` alone, unchanged,
/// and its predicate has the constant `FALSE` grant that folding requires.
fn is_folded(planned: &[&PlanNode], site: &Site<'_>) -> bool {
    let ([policy], Some(first)) = (site.chain, planned.first()) else {
        return false;
    };
    let false_grant = matches!(
        policy.operation(),
        Operation::RowPolicy(row_policy) if is_constant_false(row_policy.predicate())
    );
    false_grant && same_node(first, policy)
}

/// Whether `predicate` is the constant `FALSE`, alone or as an operand of `AND`: the grant `G`
/// of E4-6.4 in the row filter `G AND R` (E5-3.6).
fn is_constant_false(predicate: &Expression) -> bool {
    match predicate {
        Expression::Literal(Literal::Boolean(value)) => !value,
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
        } => is_constant_false(left) || is_constant_false(right),
        _ => false,
    }
}

/// Whether `mapped`, the chain of a summary `Scan`, is `base`, the chain of a `Scan` of its
/// base, with every base field mapped to the summary field of the dimension with that `base`
/// (E5-6.1 (2), E5-3.5a).
fn same_mapped_chain(base: &[&PlanNode], mapped: &[&PlanNode], summary: &Summary) -> bool {
    let rename = |column: &str| {
        summary
            .dimensions
            .iter()
            .find(|dimension| dimension.base.as_str() == column)
            .map(|dimension| dimension.field.as_str().to_owned())
    };
    base.len() == mapped.len()
        && base
            .iter()
            .zip(mapped)
            .all(|(base, mapped)| same_mapped_node(base, mapped, &rename))
}

/// Whether the row-policy node `mapped` is `base` with its base fields renamed by `rename`.
fn same_mapped_node(
    base: &PlanNode,
    mapped: &PlanNode,
    rename: &impl Fn(&str) -> Option<String>,
) -> bool {
    let same_operation = match (base.operation(), mapped.operation()) {
        (Operation::RowPolicy(base), Operation::RowPolicy(mapped)) => {
            let mut predicate = base.predicate().clone();
            rename_references(&mut predicate, rename);
            base.dataset() == mapped.dataset()
                && base.policies() == mapped.policies()
                && base.explained() == mapped.explained()
                && &predicate == mapped.predicate()
        }
        (Operation::SemiJoin(base), Operation::SemiJoin(mapped)) => {
            base.relationship() == mapped.relationship()
                && base.temporal().is_none()
                && mapped.temporal().is_none()
                && mapped_keys(base.on(), rename) == mapped.on()
                && base.related_all() == mapped.related_all()
                && base.related_visible() == mapped.related_visible()
        }
        _ => false,
    };
    same_operation && base.origin() == mapped.origin()
}

/// `on` with each column of the input, `left`, renamed by `rename`.
fn mapped_keys(
    on: &[JoinCondition],
    rename: &impl Fn(&str) -> Option<String>,
) -> Vec<JoinCondition> {
    on.iter()
        .map(|condition| JoinCondition {
            left: rename(condition.left.as_str())
                .map_or_else(|| condition.left.clone(), |field| ColumnName::new(&field)),
            right: condition.right.clone(),
        })
        .collect()
}
