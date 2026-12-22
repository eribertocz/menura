//! The conditions the rewrites of a SQL-form query with a join test (SQJ-7): the measured
//! instance of a branch, the row-policy filter of a relation, the shape of an `ON` condition,
//! and the conditions of E5-3.3a.

use std::collections::BTreeSet;

use menura_model::expression::{BinaryOperator, Expression, Literal, Reference};
use menura_model::internal_model::{NormalizedName, Relationship};
use menura_representations::logical_plan::{Operation, PlanNode};
use menura_representations::names::ColumnPrefix;
use menura_representations::paths::FollowedRelationship;

use super::branch::Branch;
use super::shared::{JoinPart, SharedRows};
use crate::context::RewriteContext;
use crate::record::RewriteRule;

/// The position of the measured instance of `branch`: the relation whose `Scan` synthesizes the
/// identity of its `Deduplicate`; `None` for the key branch.
pub(super) fn measured_relation(branch: &Branch, shared: &SharedRows) -> Option<usize> {
    let identity = branch.deduplication.as_ref()?.identity.first()?;
    let owns = |node: &PlanNode| {
        scan_of(node).is_some_and(|scan| matches!(scan.operation(), Operation::Scan { row_identity: Some(name), .. } if name == identity))
    };
    if owns(&shared.base) {
        return Some(0);
    }
    shared
        .joins
        .iter()
        .find(|join| owns(&join.right))
        .map(|join| join.relation)
}

/// The visible rows of the relation at `position` in `shared`.
pub(super) fn visible_rows(shared: &SharedRows, position: usize) -> Option<&PlanNode> {
    if position == 0 {
        return Some(&shared.base);
    }
    shared
        .joins
        .iter()
        .find(|join| join.relation == position)
        .map(|join| &join.right)
}

/// The `Scan` under the first input of each node from `node` down.
fn scan_of(node: &PlanNode) -> Option<&PlanNode> {
    let mut current = node;
    loop {
        if matches!(current.operation(), Operation::Scan { .. }) {
            return Some(current);
        }
        current = current.inputs().into_iter().next()?;
    }
}

/// Whether the `RowPolicy` directly over the `Scan` of `visible` is the constant
/// `FALSE`, alone or as an operand of `AND` (E5-3.6).
pub(super) fn filters_everything(visible: &PlanNode) -> bool {
    let mut current = visible;
    loop {
        let Some(input) = current.inputs().into_iter().next() else {
            return false;
        };
        if matches!(input.operation(), Operation::Scan { .. }) {
            return matches!(
                current.operation(),
                Operation::RowPolicy(row_policy) if is_constant_false(row_policy.predicate())
            );
        }
        current = input;
    }
}

/// Whether `predicate` is the constant `FALSE`, alone or as an operand of `AND`.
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

/// Whether the `ON` condition of `join` is exactly the equalities of the column pairs of
/// `relationship`, which it follows as `followed`, with no other conjunct (SQJ-7.3).
pub(super) fn only_equalities(
    join: &JoinPart,
    followed: &FollowedRelationship,
    relationship: &Relationship,
    prefixes: &[Option<ColumnPrefix>],
) -> bool {
    let Some(condition) = &join.condition else {
        return false;
    };
    let (a, b) = if followed.joined_is_from {
        (join.relation, followed.earlier)
    } else {
        (followed.earlier, join.relation)
    };
    let column = |position: usize, field: &NormalizedName| match prefixes.get(position) {
        Some(Some(prefix)) => prefix.column(field.as_str()).as_str().to_owned(),
        _ => field.as_str().to_owned(),
    };
    let expected: BTreeSet<(String, String)> = relationship
        .from_columns
        .iter()
        .zip(&relationship.to_columns)
        .map(|(from, to)| (column(a, from), column(b, to)))
        .collect();
    let conjuncts = conjuncts(condition);
    conjuncts.len() == expected.len()
        && conjuncts.iter().all(|conjunct| {
            column_equality(conjunct).is_some_and(|(left, right)| {
                expected.contains(&(left.clone(), right.clone()))
                    || expected.contains(&(right, left))
            })
        })
}

/// The top-level `AND` conjuncts of `condition`.
fn conjuncts(condition: &Expression) -> Vec<&Expression> {
    match condition {
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
        } => {
            let mut found = conjuncts(left);
            found.extend(conjuncts(right));
            found
        }
        _ => vec![condition],
    }
}

/// The two columns `conjunct` equates, when it is `x = y` over two column references.
fn column_equality(conjunct: &Expression) -> Option<(String, String)> {
    let Expression::Binary {
        operator: BinaryOperator::Equal,
        left,
        right,
    } = conjunct
    else {
        return None;
    };
    match (left.as_ref(), right.as_ref()) {
        (Expression::Reference(left), Expression::Reference(right)) => {
            Some((left.name.text().to_owned(), right.name.text().to_owned()))
        }
        _ => None,
    }
}

/// Whether every `from_columns` field of `relationship` is a catalog column of its `from`
/// dataset, read as is, that the catalog schema declares `nullable: false` (E5-3.3a (1)).
pub(super) fn from_columns_are_not_null(
    relationship: &Relationship,
    context: &RewriteContext<'_>,
) -> bool {
    let Some(from) = context.model.dataset(&relationship.from) else {
        return false;
    };
    relationship.from_columns.iter().all(|name| {
        from.field(name).is_some_and(|field| {
            matches!(
                field.expression,
                Some(Expression::Reference(Reference {
                    qualifier: None,
                    ..
                }))
            ) && field.typed.as_ref().is_some_and(|typed| !typed.nullable)
        })
    })
}

/// Whether `node` is a `Scan` of `dataset` with no `Filter` or `SemiJoin` over it: it reads
/// every row of `dataset` for this user (E5-3.3a (3)).
pub(super) fn is_bare_scan_of(node: &PlanNode, dataset: &NormalizedName) -> bool {
    matches!(node.operation(), Operation::Scan { dataset: scanned, .. } if scanned == dataset)
}

/// The condition of `rule` that held when it was applied to a query with a join.
pub(super) fn applied_condition(rule: RewriteRule) -> &'static str {
    match rule {
        RewriteRule::RemoveUnusedJoins => {
            "a left join to a relation no dimension, later ON condition, WHERE or identity reads"
        }
        RewriteRule::SkipDeduplication => {
            "the measured relation is not paddable and every join follows a relationship with \
             passing key_uniqueness evidence, so its rows are never repeated"
        }
        RewriteRule::InnerJoins => {
            "the left join follows a relationship forward with no other conjunct, with passing \
             orphan_keys evidence, no NULL value possible in from_columns, and every row of the \
             joined relation visible"
        }
        RewriteRule::MergeScans => {
            "the branches have no Deduplicate and differ only in their components"
        }
        RewriteRule::UseSummary => "the summary holds every condition of E5-3.5",
        RewriteRule::FoldConstants => {
            "the row-policy filter of the measured relation is the constant FALSE"
        }
    }
}
