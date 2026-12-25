//! The nodes that give a block its shape after the plan of its query (SQN-4.3 to SQN-4.7).

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::query::{Direction, NullsOrder};
use menura_model::expression::Expression;
use menura_representations::logical_plan::{
    NamedExpression, Operation, OutputSchema, PlanNode, SortItem,
};
use menura_representations::origin::{Origin, QueryLocation};

use super::walk::map_inputs;
use crate::columns::column_reference;
use crate::error::{InvariantViolation, PlanError};
use crate::rewrite::rewrite;

/// `plan`, the plan of an unaggregated block as a query of its dimensions, with its
/// `Aggregate` of keys and no component replaced by a `Project` of the same keys: one row for
/// each row of its `FROM` after its joins and `WHERE`, without deduplication (SQN-4.4,
/// SQN-4.5).
///
/// # Errors
///
/// What rebuilding the plan reports.
pub fn unaggregated(plan: &PlanNode) -> Result<PlanNode, PlanError> {
    if let Operation::Aggregate {
        input,
        keys,
        components,
    } = plan.operation()
        && components.is_empty()
    {
        return Ok(PlanNode::new(
            Operation::Project {
                input: input.clone(),
                expressions: keys.clone(),
            },
            plan.schema().clone(),
            plan.origin().clone(),
        ));
    }
    map_inputs(plan, &mut unaggregated)
}

/// `plan` with a `Filter` of `predicate` over the `Project` of its output columns, before its
/// `Sort` and `Limit` (SQN-4.5 step 2): each reference of `predicate` names an output column
/// by its output name, one of `outputs` in output order.
///
/// # Errors
///
/// An internal error for a reference to no output column.
pub fn with_having(
    plan: &PlanNode,
    predicate: &Expression,
    outputs: &[String],
    origin: &QueryLocation,
) -> Result<PlanNode, PlanError> {
    match plan.operation() {
        Operation::Sort { .. } | Operation::Limit { .. } => map_inputs(plan, &mut |input| {
            with_having(input, predicate, outputs, origin)
        }),
        _ => {
            let columns = plan.schema().columns();
            let fail =
                || PlanError::invariant(InvariantViolation::UnknownOrderColumn, plan.origin());
            let predicate = rewrite(predicate, &mut |node| {
                let Expression::Reference(reference) = node else {
                    return Ok(None);
                };
                let column = outputs
                    .iter()
                    .position(|output| output == reference.name.text())
                    .and_then(|position| columns.get(position))
                    .ok_or_else(fail)?;
                column_reference(column.name.as_str())
                    .map(Some)
                    .map_err(|violation| PlanError::invariant(violation, plan.origin()))
            })?;
            Ok(PlanNode::new(
                Operation::Filter {
                    input: Box::new(plan.clone()),
                    predicate,
                },
                plan.schema().clone(),
                Origin::Query(origin.clone()),
            ))
        }
    }
}

/// `plan` with a `Distinct` over its first `visible` columns before its `Sort` and `Limit`
/// (SQN-4.5 step 3, SQN-5.4): its hidden columns are dropped first, since `DISTINCT` compares
/// the returned columns only, and an order item of a block with `DISTINCT` reads returned
/// columns only (SQN-4.9).
///
/// # Errors
///
/// What dropping the hidden columns reports.
pub fn with_distinct(plan: &PlanNode, visible: usize) -> Result<PlanNode, PlanError> {
    let (input, rebuild): (&PlanNode, fn(Box<PlanNode>, &Operation) -> Operation) =
        match plan.operation() {
            Operation::Sort { input, .. } | Operation::Limit { input, .. } => (input, reattached),
            _ => {
                let kept = without_hidden(plan.clone(), visible)?;
                let schema = kept.schema().clone();
                let origin = kept.origin().clone();
                return Ok(PlanNode::new(
                    Operation::Distinct {
                        input: Box::new(kept),
                    },
                    schema,
                    origin,
                ));
            }
        };
    let input = with_distinct(input, visible)?;
    let schema = input.schema().clone();
    Ok(PlanNode::new(
        rebuild(Box::new(input), plan.operation()),
        schema,
        plan.origin().clone(),
    ))
}

/// `operation`, a `Sort` or a `Limit`, over `input`; any other operation unchanged.
fn reattached(input: Box<PlanNode>, operation: &Operation) -> Operation {
    match operation {
        Operation::Sort { items, .. } => Operation::Sort {
            input,
            items: items.clone(),
        },
        Operation::Limit { rows, .. } => Operation::Limit { input, rows: *rows },
        other => other.clone(),
    }
}

/// `plan` followed by a `Project` of its first `visible` columns, when it has more: its hidden
/// columns are not returned (SQN-4.2, SQN-4.3).
///
/// # Errors
///
/// An internal error for a column without a name.
pub fn without_hidden(plan: PlanNode, visible: usize) -> Result<PlanNode, PlanError> {
    let columns = plan.schema().columns();
    if columns.len() <= visible {
        return Ok(plan);
    }
    let kept: Vec<_> = columns.iter().take(visible).cloned().collect();
    let expressions = kept
        .iter()
        .map(|column| {
            Ok(NamedExpression {
                name: column.name.clone(),
                expression: column_reference(column.name.as_str())
                    .map_err(|violation| PlanError::invariant(violation, plan.origin()))?,
                derived: None,
            })
        })
        .collect::<Result<Vec<_>, PlanError>>()?;
    let origin = plan.origin().clone();
    Ok(PlanNode::new(
        Operation::Project {
            input: Box::new(plan),
            expressions,
        },
        OutputSchema::new(kept),
        origin,
    ))
}

/// `plan`, the plan of a nested query whose order ends with a `Sort`, with the tie-breakers of
/// SQN-4.7 appended to its `Sort`, every one of its first `visible` columns that no item lists
/// and whose type is not `list`, `ASC NULLS LAST`, then a `Limit` of `rows` (SQN-2.7).
#[must_use]
pub fn nested_limit(
    plan: &PlanNode,
    visible: usize,
    rows: u64,
    origin: &QueryLocation,
) -> PlanNode {
    let sorted = match plan.operation() {
        Operation::Sort { input, items } => {
            let mut items = items.clone();
            for column in plan.schema().columns().iter().take(visible) {
                let listed = items.iter().any(|item| item.column == column.name);
                let is_list = matches!(column.logical_type, LogicalType::List { .. });
                if !listed && !is_list {
                    items.push(SortItem {
                        column: column.name.clone(),
                        direction: Direction::Asc,
                        nulls: NullsOrder::Last,
                    });
                }
            }
            PlanNode::new(
                Operation::Sort {
                    input: input.clone(),
                    items,
                },
                plan.schema().clone(),
                plan.origin().clone(),
            )
        }
        _ => plan.clone(),
    };
    let schema = sorted.schema().clone();
    PlanNode::new(
        Operation::Limit {
            input: Box::new(sorted),
            rows,
        },
        schema,
        Origin::Query(origin.clone()),
    )
}
