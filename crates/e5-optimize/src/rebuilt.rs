//! A plan operation rebuilt around new inputs, copying none of its old inputs.
//!
//! Cloning an operation copies the whole plan below it. A rewrite that rebuilds every node of
//! a plan would then copy each subtree once per node above it, quadratic in the depth of the
//! plan; rebuilding with the new inputs only keeps it linear (R13).

use menura_representations::logical_plan::{Operation, PlanNode};

use crate::plan_inputs::input_mut;

/// `operation` with each input at an index of `PlanNode::inputs` replaced by `input(index,
/// old)`, every other member copied. An input `input_mut` cannot replace, such as the
/// related rows of a `SemiJoin`, is kept.
pub(crate) fn rebuilt(
    operation: &Operation,
    mut input: impl FnMut(usize, &PlanNode) -> PlanNode,
) -> Operation {
    let mut one = |index: usize, old: &PlanNode| Box::new(input(index, old));
    match operation {
        Operation::Join {
            left,
            right,
            relationship,
            kind,
            on,
            temporal,
            right_prefix,
        } => Operation::Join {
            left: one(0, left),
            right: one(1, right),
            relationship: relationship.clone(),
            kind: *kind,
            on: on.clone(),
            temporal: temporal.clone(),
            right_prefix: right_prefix.clone(),
        },
        Operation::Stitch {
            branches,
            keys,
            columns,
        } => Operation::Stitch {
            branches: branches
                .iter()
                .enumerate()
                .map(|(index, branch)| *one(index, branch))
                .collect(),
            keys: keys.clone(),
            columns: columns.clone(),
        },
        // The other operations are rare and small above their inputs: they are copied whole,
        // then their inputs replaced.
        other => match with_one_input(other, |old| *one(0, old)) {
            Some(operation) => operation,
            None => replaced_inputs(other, one),
        },
    }
}

/// `operation`, copied whole, with each input replaced by `one(index, old)`.
fn replaced_inputs(
    operation: &Operation,
    mut one: impl FnMut(usize, &PlanNode) -> Box<PlanNode>,
) -> Operation {
    let mut operation = operation.clone();
    let mut index = 0;
    while let Some(slot) = input_mut(&mut operation, index) {
        *slot = *one(index, slot);
        index = index.saturating_add(1);
    }
    operation
}

/// `operation` with its one input replaced by `input(old)`, when it is an operation with a
/// single input that this module rebuilds; `None` otherwise.
fn with_one_input(
    operation: &Operation,
    mut input: impl FnMut(&PlanNode) -> PlanNode,
) -> Option<Operation> {
    with_row_input(operation, &mut input).or_else(|| with_result_input(operation, &mut input))
}

/// `operation` with its input replaced by `input(old)`, when it keeps or drops rows of its
/// input without computing new ones: a filter, a row-policy node or a `Deduplicate`.
fn with_row_input(
    operation: &Operation,
    input: &mut dyn FnMut(&PlanNode) -> PlanNode,
) -> Option<Operation> {
    let mut one = |old: &PlanNode| Box::new(input(old));
    let rebuilt = match operation {
        Operation::Filter { input, predicate } => Operation::Filter {
            input: one(input),
            predicate: predicate.clone(),
        },
        Operation::ShiftedFilter {
            input,
            predicate,
            range,
        } => Operation::ShiftedFilter {
            input: one(input),
            predicate: predicate.clone(),
            range: range.clone(),
        },
        Operation::SemiJoin(semi_join) => {
            Operation::SemiJoin(semi_join.with_input(*one(semi_join.input())))
        }
        Operation::RowPolicy(row_policy) => {
            Operation::RowPolicy(row_policy.with_input(*one(row_policy.input())))
        }
        Operation::Deduplicate {
            input,
            group,
            identity,
        } => Operation::Deduplicate {
            input: one(input),
            group: group.clone(),
            identity: identity.clone(),
        },
        _ => return None,
    };
    Some(rebuilt)
}

/// `operation` with its input replaced by `input(old)`, when it computes, orders or limits the
/// rows of its input: an `Aggregate`, `Project`, `Sort`, `Limit` or `Rank`.
fn with_result_input(
    operation: &Operation,
    input: &mut dyn FnMut(&PlanNode) -> PlanNode,
) -> Option<Operation> {
    let mut one = |old: &PlanNode| Box::new(input(old));
    let rebuilt = match operation {
        Operation::Aggregate {
            input,
            keys,
            components,
        } => Operation::Aggregate {
            input: one(input),
            keys: keys.clone(),
            components: components.clone(),
        },
        Operation::Project { input, expressions } => Operation::Project {
            input: one(input),
            expressions: expressions.clone(),
        },
        Operation::Sort { input, items } => Operation::Sort {
            input: one(input),
            items: items.clone(),
        },
        Operation::Limit { input, rows } => Operation::Limit {
            input: one(input),
            rows: *rows,
        },
        Operation::Rank { input, rankings } => Operation::Rank {
            input: one(input),
            rankings: rankings.clone(),
        },
        _ => return None,
    };
    Some(rebuilt)
}
