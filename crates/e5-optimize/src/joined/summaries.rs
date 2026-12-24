//! E5-3.5 for a branch of a SQL-form query with a join (SQJ-7.5 to SQJ-7.8): which branches
//! are considered for a summary, the wide-table branch whose conditions decide which summary
//! it may use (SQJ-7.7), and the branch that reads the summary in place of the `FROM` relation
//! (SQJ-7.8).

use menura_contracts::types::common::Step;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::expression::{BinaryOperator, Expression};
use menura_representations::logical_plan::{NamedExpression, Operation, PlanNode};
use menura_representations::names::ColumnPrefix;
use menura_representations::query_tree::RelationJoinKind;

use super::branch::Branch;
use super::conditions::{applied_condition, only_equalities};
use super::shared::{JoinPart, SharedRows, computed_node};
use crate::context::RewriteContext;
use crate::record::{RewriteOutcome, RewriteRecord, RewriteSubject};
use crate::rewrites::summaries::eligibility::SummaryUse;
use crate::rewrites::summaries::selection::select_with;
use crate::rewrites::summaries::summary_branch::Mapping;

/// The branch that reads the summary E5-4 selects for `branch`, with the records of every
/// summary of the `FROM` relation's dataset considered for it (SQJ-7.9, E5-3.8); `None` and no
/// record when `branch` does not meet SQJ-7.5. `prefixes` are the column prefixes of the
/// relations of `FROM`, by position.
pub(super) fn select_summary(
    branch: &Branch,
    shared: &SharedRows,
    context: &RewriteContext<'_>,
    prefixes: &[Option<ColumnPrefix>],
) -> (Option<Branch>, Vec<RewriteRecord>) {
    let mut records = Vec::new();
    if !is_considered(branch, shared, context, prefixes) {
        return (None, records);
    }
    let wide = branch.plan(&wide_rows(shared));
    let chosen = select_with(&wide, context, &mut records, |summary_use| {
        summary_branch(branch, shared, summary_use)
    });
    (chosen, records)
}

/// The explanation entry of `record`, an E5-3.5 record of a branch of a query with a join: its
/// subject is the summary considered (SQJ-7.9); `None` for a record of another subject.
pub(super) fn summary_entry(record: &RewriteRecord) -> Option<ExplanationEntry> {
    let RewriteSubject::Summary(summary) = &record.subject else {
        return None;
    };
    let (decision, reason) = match &record.outcome {
        RewriteOutcome::Applied => ("applied", applied_condition(record.rule).to_owned()),
        RewriteOutcome::Rejected { failed_condition } => {
            ("rejected", format!("condition not met: {failed_condition}"))
        }
    };
    Some(ExplanationEntry {
        code: record.rule.rule_id(),
        step: Step::E5,
        subject: Subject::Summary(summary.clone()),
        decision: decision.to_owned(),
        reason,
    })
}

/// SQJ-7.5: after E5-3.1 to E5-3.4, `branch` has no `Deduplicate`, its one measured instance
/// is the `FROM` relation, and every remaining join is `left` or `inner` and follows a
/// relationship forward with no other conjunct in its `ON`. A key branch and a branch E5-3.4
/// merged from several measured instances are never considered.
fn is_considered(
    branch: &Branch,
    shared: &SharedRows,
    context: &RewriteContext<'_>,
    prefixes: &[Option<ColumnPrefix>],
) -> bool {
    branch.deduplication.is_none()
        && branch.relations == [0]
        && shared.joins.iter().all(|join| {
            matches!(join.kind, RelationJoinKind::Left | RelationJoinKind::Inner)
                && join.relationships.iter().any(|followed| {
                    followed.forward
                        && context
                            .model
                            .relationship(&followed.relationship)
                            .is_some_and(|found| only_equalities(join, followed, found, prefixes))
                })
        })
}

/// The rows of the wide-table branch the conditions of E5-3.5 are read on (SQJ-7.7): the
/// visible rows of the `FROM` relation, a `Filter` of the `WHERE` predicate and of every `ON`
/// condition, so that a field of the `FROM` relation they read is a field of the branch, and
/// the `Project` of the expression dimensions. A field of another relation is no column of
/// the home `Scan`, so it is no condition on the summary.
fn wide_rows(shared: &SharedRows) -> PlanNode {
    let mut predicates: Vec<Expression> = Vec::new();
    let mut origin = None;
    if let Some((predicate, filter_origin)) = &shared.filter {
        predicates.push(predicate.clone());
        origin = Some(filter_origin.clone());
    }
    predicates.extend(
        shared
            .joins
            .iter()
            .filter_map(|join| join.condition.clone()),
    );
    let origin = origin.or_else(|| shared.joins.first().map(|join| join.origin.clone()));
    let mut node = shared.base.clone();
    let conjunction = predicates
        .into_iter()
        .reduce(|left, right| Expression::Binary {
            operator: BinaryOperator::And,
            left: Box::new(left),
            right: Box::new(right),
        });
    if let (Some(predicate), Some(origin)) = (conjunction, origin) {
        let schema = node.schema().clone();
        node = PlanNode::new(
            Operation::Filter {
                input: Box::new(node),
                predicate,
            },
            schema,
            origin,
        );
    }
    match &shared.computed {
        Some((computed, columns, origin)) => computed_node(node, computed, columns, origin),
        None => node,
    }
}

/// SQJ-7.8: `branch` reading the summary of `summary_use` in place of the `FROM` relation. Its
/// own joined rows replace the `Scan` of the `FROM` relation, and only it, with a `Scan` of the
/// summary under the mapped policy chain; every join keeps its position, kind and followed
/// relationships, its `ON` condition mapped; the `WHERE` predicate, the expression dimensions
/// and the keys are mapped, and the components are the recomposed ones (SUM-3.1). `None` when
/// a node reads a column of the `FROM` relation that no summary field maps.
fn summary_branch(
    branch: &Branch,
    shared: &SharedRows,
    summary_use: &SummaryUse,
) -> Option<Branch> {
    let mapping = Mapping::new(summary_use, home_scan(&shared.base)?);
    let rows = summary_rows(shared, &mapping)?;
    let recomposed = summary_use.components();
    if recomposed.len() != branch.components.len() {
        return None;
    }
    Some(Branch {
        keys: branch
            .keys
            .iter()
            .map(|key| mapped(key, &mapping))
            .collect::<Option<Vec<_>>>()?,
        components: recomposed
            .iter()
            .cloned()
            .zip(branch.components.iter().map(|(_, column)| column.clone()))
            .collect(),
        rows: Some(rows.plan()?),
        ..branch.clone()
    })
}

/// The joined rows `shared` reading the summary of `mapping` in place of the `FROM` relation
/// (SQJ-7.8): its visible rows, then every join with its `ON` condition mapped, the `WHERE`
/// predicate and the expression dimensions mapped; `None` when one reads a column of the
/// `FROM` relation that no summary field maps.
fn summary_rows(shared: &SharedRows, mapping: &Mapping<'_>) -> Option<SharedRows> {
    let joins = shared
        .joins
        .iter()
        .map(|join| {
            let condition = match &join.condition {
                Some(condition) => Some(mapping.expression(condition)?),
                None => None,
            };
            Some(JoinPart {
                condition,
                ..join.clone()
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let filter = match &shared.filter {
        Some((predicate, origin)) => Some((mapping.expression(predicate)?, origin.clone())),
        None => None,
    };
    let computed = match &shared.computed {
        Some((computed, columns, origin)) => Some((
            computed
                .iter()
                .map(|dimension| mapped(dimension, mapping))
                .collect::<Option<Vec<_>>>()?,
            columns.clone(),
            origin.clone(),
        )),
        None => None,
    };
    Some(SharedRows {
        base: mapping.visible_rows(&shared.base)?,
        joins,
        filter,
        computed,
    })
}

/// `named` with its expression mapped by `mapping`; `None` when it reads a column of the
/// `FROM` relation that no summary field maps.
fn mapped(named: &NamedExpression, mapping: &Mapping<'_>) -> Option<NamedExpression> {
    Some(NamedExpression {
        expression: mapping.expression(&named.expression)?,
        ..named.clone()
    })
}

/// The `Scan` under the policy chain of `visible`, the visible rows of a relation.
fn home_scan(visible: &PlanNode) -> Option<&PlanNode> {
    let mut node = visible;
    while let Some(input) = node.row_policy_input() {
        node = input;
    }
    matches!(node.operation(), Operation::Scan { .. }).then_some(node)
}
