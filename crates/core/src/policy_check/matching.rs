//! How the policy chain of a `Scan` of the output plan matches a chain of the plan E4 built
//! (E5-6.1 (1), (2), (3a)).

use menura_model::expression::{BinaryOperator, Expression, Literal};
use menura_model::internal_model::Summary;
use menura_representations::logical_plan::{JoinCondition, Operation, PlanNode};
use menura_representations::names::ColumnName;

use super::chains::{same_chain, same_node};
use super::rename::rename_references;

/// Whether `output`, the chain of a `Scan` of the output plan, is `planned`, the chain of a
/// `Scan` of the plan E4 built: node for node (1), or, when the `Scan` reads `summary`, with
/// every base field mapped to the summary field of the dimension with that `base` (2).
pub(super) fn same_site_chain(
    planned: &[&PlanNode],
    output: &[&PlanNode],
    summary: Option<&Summary>,
) -> bool {
    match summary {
        None => same_chain(planned, output),
        Some(summary) => {
            planned.len() == output.len()
                && planned
                    .iter()
                    .zip(output)
                    .all(|(planned, output)| same_mapped_node(planned, output, summary))
        }
    }
}

/// Whether `output`, the chain of the home `Scan` of a branch E5-3.6 folded, is the first node
/// of `planned` alone, a `RowPolicy` with the constant `FALSE` grant that folding requires,
/// unchanged, or mapped onto `summary` as in (2) when the `Scan` reads one (E5-6.1 (3a)).
pub(super) fn folded_chain(
    planned: &[&PlanNode],
    output: &[&PlanNode],
    summary: Option<&Summary>,
) -> bool {
    let ([policy], Some(first)) = (output, planned.first()) else {
        return false;
    };
    let false_grant = matches!(
        policy.operation(),
        Operation::RowPolicy(row_policy) if is_constant_false(row_policy.predicate())
    );
    let same = match summary {
        None => same_node(first, policy),
        Some(summary) => same_mapped_node(first, policy, summary),
    };
    false_grant && same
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

/// The summary field of the dimension of `summary` whose `base` is `column`, if one is.
fn summary_field(summary: &Summary, column: &str) -> Option<String> {
    summary
        .dimensions
        .iter()
        .find(|dimension| dimension.base.as_str() == column)
        .map(|dimension| dimension.field.as_str().to_owned())
}

/// Whether the row-policy node `mapped` is `base` with its base fields mapped to the fields of
/// `summary` (E5-3.5a).
fn same_mapped_node(base: &PlanNode, mapped: &PlanNode, summary: &Summary) -> bool {
    let rename = |column: &str| summary_field(summary, column);
    let same_operation = match (base.operation(), mapped.operation()) {
        (Operation::RowPolicy(base), Operation::RowPolicy(mapped)) => {
            let mut predicate = base.predicate().clone();
            rename_references(&mut predicate, &rename);
            base.dataset() == mapped.dataset()
                && base.policies() == mapped.policies()
                && base.explained() == mapped.explained()
                && &predicate == mapped.predicate()
        }
        (Operation::SemiJoin(base), Operation::SemiJoin(mapped)) => {
            base.relationship() == mapped.relationship()
                && base.temporal().is_none()
                && mapped.temporal().is_none()
                && mapped_keys(base.on(), &rename) == mapped.on()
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
