//! The operation of a node with its first input replaced, as the removal of an unused `Join`
//! rebuilds the chain above it (E5-3.1).

use menura_representations::logical_plan::{Operation, PlanNode};

use crate::plan_inputs::input_mut;

/// The `Filter` or `ShiftedFilter` `operation` with `input` in place of its input; another
/// operation is returned unchanged.
fn replace_filter_input(operation: &Operation, input: Box<PlanNode>) -> Operation {
    match operation {
        Operation::Filter { predicate, .. } => Operation::Filter {
            input,
            predicate: predicate.clone(),
        },
        Operation::ShiftedFilter {
            predicate, range, ..
        } => Operation::ShiftedFilter {
            input,
            predicate: predicate.clone(),
            range: range.clone(),
        },
        _ => operation.clone(),
    }
}

/// The `Project`, `Sort`, `Limit` or `Rank` `operation` with `input` in place of its input;
/// another operation is returned unchanged.
fn replace_output_input(operation: &Operation, input: Box<PlanNode>) -> Operation {
    match operation {
        Operation::Project { expressions, .. } => Operation::Project {
            input,
            expressions: expressions.clone(),
        },
        Operation::Sort { items, .. } => Operation::Sort {
            input,
            items: items.clone(),
        },
        Operation::Limit { rows, .. } => Operation::Limit { input, rows: *rows },
        Operation::Rank { rankings, .. } => Operation::Rank {
            input,
            rankings: rankings.clone(),
        },
        _ => operation.clone(),
    }
}

/// `operation` with its first input, `left` for a `Join`, replaced by `input`. An operation
/// without one is returned unchanged.
pub(super) fn replace_input(operation: &Operation, input: PlanNode) -> Operation {
    let input = Box::new(input);
    match operation {
        Operation::Join { .. } => replace_left(operation, input),
        Operation::Filter { .. } | Operation::ShiftedFilter { .. } => {
            replace_filter_input(operation, input)
        }
        Operation::Deduplicate {
            group, identity, ..
        } => Operation::Deduplicate {
            input,
            group: group.clone(),
            identity: identity.clone(),
        },
        Operation::Aggregate {
            keys, components, ..
        } => Operation::Aggregate {
            input,
            keys: keys.clone(),
            components: components.clone(),
        },
        Operation::Project { .. }
        | Operation::Sort { .. }
        | Operation::Limit { .. }
        | Operation::Rank { .. } => replace_output_input(operation, input),
        // A row-policy node keeps everything but its input, without a copy of the input it
        // loses (E4-6.12).
        Operation::RowPolicy(row_policy) => Operation::RowPolicy(row_policy.with_input(*input)),
        Operation::SemiJoin(semi_join) => Operation::SemiJoin(semi_join.with_input(*input)),
        Operation::ToDate { .. } | Operation::Window { .. } => {
            let mut operation = operation.clone();
            if let Some(slot) = input_mut(&mut operation, 0) {
                *slot = *input;
            }
            operation
        }
        Operation::Scan { .. }
        | Operation::Periods { .. }
        | Operation::Population { .. }
        | Operation::Snapshot { .. }
        | Operation::Stitch { .. }
        | Operation::Concatenate { .. }
        | Operation::SetOperation { .. }
        | Operation::Distinct { .. }
        | Operation::WindowFunctions { .. }
        | Operation::Lookup { .. }
        | Operation::PeriodRange { .. }
        | Operation::RelationJoin { .. }
        | Operation::FullJoin { .. } => operation.clone(),
    }
}

/// The `Join` `operation` with `input` in place of its left input. Another
/// operation is returned unchanged.
fn replace_left(operation: &Operation, input: Box<PlanNode>) -> Operation {
    match operation {
        Operation::Join {
            right,
            relationship,
            kind,
            on,
            temporal,
            right_prefix,
            ..
        } => Operation::Join {
            left: input,
            right: right.clone(),
            relationship: relationship.clone(),
            kind: *kind,
            on: on.clone(),
            temporal: temporal.clone(),
            right_prefix: right_prefix.clone(),
        },
        _ => operation.clone(),
    }
}
