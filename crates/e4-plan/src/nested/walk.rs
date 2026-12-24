//! A plan rebuilt with its inputs mapped, for the plans of nested queries (SQN-4).

use menura_representations::logical_plan::{Operation, PlanNode};

use crate::error::PlanError;

/// `node` with each input replaced by what `map` returns for it. Only the nodes of a block
/// that can read a nested query are entered: joins, filters, deduplication, aggregation,
/// projection, stitching, lookups, ranking, sorting and limiting. Any other node, such as a
/// row-policy node, which reads a dataset of the model only (E4-6.11), is returned unchanged.
///
/// # Errors
///
/// What `map` returns.
pub(super) fn map_inputs(
    node: &PlanNode,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<PlanNode, PlanError> {
    let operation = match node.operation().clone() {
        operation @ (Operation::Join { .. } | Operation::RelationJoin { .. }) => {
            joined(operation, map)?
        }
        operation @ (Operation::Stitch { .. } | Operation::Lookup { .. }) => {
            combined(operation, map)?
        }
        operation => match single_input(operation, map)? {
            Some(operation) => operation,
            None => return Ok(node.clone()),
        },
    };
    Ok(PlanNode::new(
        operation,
        node.schema().clone(),
        node.origin().clone(),
    ))
}

/// `operation`, a join, with both inputs mapped.
fn joined(
    operation: Operation,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<Operation, PlanError> {
    let mut mapped = |input: &PlanNode| map(input).map(Box::new);
    Ok(match operation {
        Operation::Join {
            left,
            right,
            relationship,
            kind,
            on,
            temporal,
            right_prefix,
        } => Operation::Join {
            left: mapped(&left)?,
            right: mapped(&right)?,
            relationship,
            kind,
            on,
            temporal,
            right_prefix,
        },
        Operation::RelationJoin {
            left,
            right,
            relation,
            kind,
            condition,
            relationships,
            right_prefix,
        } => Operation::RelationJoin {
            left: mapped(&left)?,
            right: mapped(&right)?,
            relation,
            kind,
            condition,
            relationships,
            right_prefix,
        },
        other => other,
    })
}

/// `operation`, a `Stitch` or a `Lookup`, with every input mapped.
fn combined(
    operation: Operation,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<Operation, PlanError> {
    Ok(match operation {
        Operation::Stitch {
            branches,
            keys,
            columns,
        } => Operation::Stitch {
            branches: branches.iter().map(&mut *map).collect::<Result<_, _>>()?,
            keys,
            columns,
        },
        Operation::Lookup {
            result,
            value,
            mapping,
            columns,
        } => Operation::Lookup {
            result: Box::new(map(&result)?),
            value: Box::new(map(&value)?),
            mapping,
            columns,
        },
        other => other,
    })
}

/// `operation` with its one input mapped, when it is a node of a block with one input;
/// `None` for any other node.
fn single_input(
    operation: Operation,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<Option<Operation>, PlanError> {
    let mut mapped = |input: &PlanNode| map(input).map(Box::new);
    Ok(Some(match operation {
        Operation::Filter { input, predicate } => Operation::Filter {
            input: mapped(&input)?,
            predicate,
        },
        Operation::Deduplicate {
            input,
            group,
            identity,
        } => Operation::Deduplicate {
            input: mapped(&input)?,
            group,
            identity,
        },
        Operation::Aggregate {
            input,
            keys,
            components,
        } => Operation::Aggregate {
            input: mapped(&input)?,
            keys,
            components,
        },
        Operation::Project { input, expressions } => Operation::Project {
            input: mapped(&input)?,
            expressions,
        },
        Operation::Rank { input, rankings } => Operation::Rank {
            input: mapped(&input)?,
            rankings,
        },
        Operation::Sort { input, items } => Operation::Sort {
            input: mapped(&input)?,
            items,
        },
        Operation::Limit { input, rows } => Operation::Limit {
            input: mapped(&input)?,
            rows,
        },
        _ => return Ok(None),
    }))
}
