//! Mutable access to the inputs of a plan operation, for rewrites that replace one input or
//! rebuild a node with new inputs.

use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{Operation, PlanNode, SnapshotMissing, SnapshotOver};

use crate::checked::rebuilt_node;
use crate::rebuilt::rebuilt;

/// `node` with each of its inputs replaced by `map(index, input)`, where `index` is the
/// position of the input in `PlanNode::inputs`, in that order. The operation and origin of
/// `node` are kept, and its schema derived again from the new inputs where its operation
/// defines it from them (E4-3); its old inputs are not copied.
pub(crate) fn map_inputs(
    node: &PlanNode,
    map: impl FnMut(usize, &PlanNode) -> PlanNode,
) -> PlanNode {
    let operation = rebuilt(node.operation(), map);
    rebuilt_node(node, operation)
}

/// The inputs of `node` that a rewrite may replace, with their index in `PlanNode::inputs`:
/// every input but the related rows of a `SemiJoin`, which are part of the node (E4-6.11) and
/// shared by every reader of the same visible rows (E4-6.5c).
pub(crate) fn rewritable_inputs(node: &PlanNode) -> Vec<(usize, &PlanNode)> {
    let inputs = node.inputs();
    let count = match node.operation() {
        Operation::SemiJoin(_) => 1,
        _ => inputs.len(),
    };
    inputs.into_iter().enumerate().take(count).collect()
}

/// The input of `operation` at `index`, in the order of `PlanNode::inputs`, or `None` when
/// the operation has no input at that index.
pub(crate) fn input_mut(operation: &mut Operation, index: usize) -> Option<&mut PlanNode> {
    match operation {
        Operation::Scan { .. } | Operation::Periods { .. } => None,
        Operation::Join { left, right, .. }
        | Operation::RelationJoin { left, right, .. }
        | Operation::FullJoin { left, right, .. }
        | Operation::SetOperation { left, right, .. } => pair(left, right, index),
        // The related rows of a `SemiJoin` are part of the node, which E5 never changes
        // (E4-6.11, E4-6.12): only the input below it can be replaced.
        Operation::SemiJoin(semi_join) => (index == 0).then_some(semi_join.input_mut()),
        Operation::RowPolicy(row_policy) => (index == 0).then_some(row_policy.input_mut()),
        Operation::Population { input, periods, .. } => pair(input, periods, index),
        Operation::Snapshot { input, rule } => match index {
            0 => Some(input.as_mut()),
            _ => snapshot_input_mut(&mut rule.over, index.saturating_sub(1)),
        },
        Operation::Stitch { branches, .. } => branches.get_mut(index),
        Operation::Concatenate { inputs } => inputs.get_mut(index),
        Operation::Lookup { result, value, .. } => pair(result, value, index),
        Operation::Window { input, keys, .. } => pair(input, keys, index),
        Operation::Filter { input, .. }
        | Operation::ShiftedFilter { input, .. }
        | Operation::Deduplicate { input, .. }
        | Operation::ToDate { input, .. }
        | Operation::Aggregate { input, .. }
        | Operation::Project { input, .. }
        | Operation::PeriodRange { input, .. }
        | Operation::Rank { input, .. }
        | Operation::Distinct { input }
        | Operation::WindowFunctions { input, .. }
        | Operation::Sort { input, .. }
        | Operation::Limit { input, .. } => (index == 0).then_some(input.as_mut()),
    }
}

/// `first` at `index` 0 and `second` at `index` 1, the inputs of an operation with two.
fn pair<'node>(
    first: &'node mut PlanNode,
    second: &'node mut PlanNode,
    index: usize,
) -> Option<&'node mut PlanNode> {
    match index {
        0 => Some(first),
        1 => Some(second),
        _ => None,
    }
}

/// The plan of the snapshot rule over `over` at `index`, in the order of
/// `SnapshotRule::inputs`: `expected`, then the `carried` or `added` rows.
fn snapshot_input_mut(over: &mut SnapshotOver, index: usize) -> Option<&mut PlanNode> {
    let SnapshotOver::Time(time) = over else {
        return None;
    };
    match (index, &mut time.missing) {
        (0, _) => Some(time.expected.as_mut()),
        (1, SnapshotMissing::CarryForward { carried, .. }) => Some(carried.as_mut()),
        (1, SnapshotMissing::Zero { added }) => Some(added.as_mut()),
        _ => None,
    }
}

/// The dataset of the home `Scan` of the branch or node `node`: the first input of each node,
/// down to a `Scan`. `None` when the first inputs end without one.
pub(crate) fn home_dataset(node: &PlanNode) -> Option<&NormalizedName> {
    let mut current = node;
    loop {
        if let Operation::Scan { dataset, .. } = current.operation() {
            return Some(dataset);
        }
        current = current.inputs().into_iter().next()?;
    }
}
