//! The logical plan: the output of E4 and E5 (E4-3), a tree of typed nodes, each with its
//! output schema and origin.

mod coverage;
mod items;
mod lookup;
mod operation;
mod policy_nodes;
#[cfg(test)]
mod policy_nodes_tests;
mod population;
mod pruning;
#[cfg(test)]
mod pruning_tests;
mod rank;
mod schema;
mod set_operation;
mod shared_steps;
mod shift;
mod shift_calendar;
mod snapshot;
#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod test_kinds;
#[cfg(test)]
mod tests;
mod to_date;
mod visits;
mod window;
mod window_functions;

pub use coverage::{TemporalCoverage, comparison_type};
pub use items::{
    AggregateComponent, DerivedFormula, JoinCondition, JoinKind, NamedExpression, Recomposition,
    SortItem, StitchColumn,
};
pub use lookup::{LookupColumn, LookupKey};
pub use operation::Operation;
pub use policy_nodes::{PolicyNames, RowPolicyOperation, SemiJoinOperation};
pub use population::{Membership, PopulationRule};
pub use pruning::CarriedColumns;
pub use rank::RankColumn;
pub use schema::{OutputSchema, SchemaColumn};
pub use set_operation::SetOperator;
pub use shift::{PeriodShift, ShiftedRange};
pub use snapshot::{SnapshotMissing, SnapshotOver, SnapshotRule, TimeSnapshot, UnitKey};
pub use to_date::{ToDateGrains, ToDateRange};
pub use visits::VisitedNodes;
pub use window::{WindowExtent, WindowPeriods};
pub use window_functions::{WindowFrame, WindowFunction, WindowFunctionColumn};

use crate::origin::Origin;

/// One node of a logical plan (E4-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanNode {
    operation: Operation,
    schema: OutputSchema,
    origin: Origin,
}

impl PlanNode {
    /// The node that performs `operation`, produces `schema` and comes from `origin`.
    #[must_use]
    pub fn new(operation: Operation, schema: OutputSchema, origin: Origin) -> Self {
        Self {
            operation,
            schema,
            origin,
        }
    }

    /// What the node does, with its inputs.
    #[must_use]
    pub fn operation(&self) -> &Operation {
        &self.operation
    }

    /// The columns the node produces.
    #[must_use]
    pub fn schema(&self) -> &OutputSchema {
        &self.schema
    }

    /// The input element the node comes from.
    #[must_use]
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// Whether this node is a row-policy node, a `RowPolicy` or a `SemiJoin` (E4-6.11),
    /// recognized by its kind, never by its position or origin.
    #[must_use]
    pub fn is_row_policy_node(&self) -> bool {
        matches!(
            self.operation,
            Operation::RowPolicy(_) | Operation::SemiJoin(_)
        )
    }

    /// The input of a row-policy node (E4-6.11): the rows it keeps some of; `None` for any
    /// other node.
    #[must_use]
    pub fn row_policy_input(&self) -> Option<&PlanNode> {
        match &self.operation {
            Operation::RowPolicy(row_policy) => Some(row_policy.input()),
            Operation::SemiJoin(semi_join) => Some(semi_join.input()),
            _ => None,
        }
    }

    /// Whether the plan rooted at this node is a **simple plan**: it has no `Stitch`, no
    /// `Lookup` and no `Deduplicate` node (E4-4.2).
    #[must_use]
    pub fn is_simple_plan(&self) -> bool {
        self.distinct_nodes().into_iter().all(|node| {
            !matches!(
                node.operation,
                Operation::Stitch { .. } | Operation::Lookup { .. } | Operation::Deduplicate { .. }
            )
        })
    }

    /// The input nodes, in order: none for `Scan` and `Periods`, `left` then `right` for `Join`,
    /// `RelationJoin` and `FullJoin`, `input`,
    /// `related_all` then `related_visible` for `SemiJoin`, `input` then `periods` for
    /// `Population`, `input` then the plans of its rule for `Snapshot` (`SnapshotRule::inputs`),
    /// the branches for `Stitch`, the inputs for `Concatenate`, `left` then `right` for
    /// `SetOperation`, `result` then `value` for `Lookup`, `input` then `keys` for
    /// `Window`, and the one input
    /// otherwise.
    #[must_use]
    pub fn inputs(&self) -> Vec<&PlanNode> {
        match &self.operation {
            Operation::Scan { .. } | Operation::Periods { .. } => Vec::new(),
            Operation::Join { left, right, .. }
            | Operation::RelationJoin { left, right, .. }
            | Operation::FullJoin { left, right, .. } => vec![left, right],
            Operation::SemiJoin(semi_join) => vec![
                semi_join.input(),
                semi_join.related_all(),
                semi_join.related_visible(),
            ],
            Operation::RowPolicy(row_policy) => vec![row_policy.input()],
            Operation::Population { input, periods, .. } => vec![input, periods],
            Operation::Snapshot { input, rule } => {
                let mut inputs = vec![input.as_ref()];
                inputs.extend(rule.inputs());
                inputs
            }
            Operation::Stitch { branches, .. } => branches.iter().collect(),
            Operation::Concatenate { inputs } => inputs.iter().collect(),
            Operation::SetOperation { left, right, .. } => vec![left, right],
            Operation::Lookup { result, value, .. } => vec![result, value],
            Operation::Window { input, keys, .. } => vec![input, keys],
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
            | Operation::Limit { input, .. } => vec![input],
        }
    }
}
