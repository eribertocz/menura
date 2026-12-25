//! The lineage of a chain of row nodes of a logical plan: `Filter`, `ShiftedFilter`,
//! `RowPolicy` and `SemiJoin` nodes stacked on one another (PLN-4.5, E4-6.5).

use menura_representations::logical_plan::{Operation, PlanNode};
use menura_representations::names::ColumnPrefix;

use super::joins::semi_join;
use crate::compile::InternalError;
use crate::lineage::provenance::NodeLineage;
use crate::lineage::references::columns_read;
use crate::lineage::scan::Sources;

impl Sources<'_> {
    /// The lineage of the chain of row nodes that ends at `node`: the `Filter`,
    /// `ShiftedFilter`, `RowPolicy` and `SemiJoin` nodes stacked on one another, each the input
    /// of the next, whose first input's `Scan` columns are under `prefix`. The chain is walked
    /// down its inputs, then each node is applied from the first, so that a long chain, such
    /// as the `SemiJoin` nodes of many propagated policies (E4-6.5), takes no stack in its
    /// length.
    pub(super) fn row_nodes(
        &self,
        node: &PlanNode,
        prefix: Option<&ColumnPrefix>,
    ) -> Result<NodeLineage, InternalError> {
        let mut chain = vec![node];
        let mut first = row_node_input(node);
        while let Some(input) = first {
            match row_node_input(input) {
                Some(below) => {
                    chain.push(input);
                    first = Some(below);
                }
                None => break,
            }
        }
        let first = first.ok_or_else(|| InternalError::new("core", "a row node without input"))?;
        let mut lineage = self.node(first, prefix)?;
        for row_node in chain.into_iter().rev() {
            lineage = self.row_node(row_node, lineage)?;
        }
        Ok(lineage)
    }

    /// The lineage of the row node `node` over `input`, the lineage of its input: a filter or a
    /// `RowPolicy` reads its predicate's columns in every branch (PLN-4.5); a `SemiJoin` as
    /// [`semi_join`] states.
    fn row_node(
        &self,
        node: &PlanNode,
        mut input: NodeLineage,
    ) -> Result<NodeLineage, InternalError> {
        let Operation::SemiJoin(semi_join_node) = node.operation() else {
            let read = input.provenance_of(filter_columns(node.operation()));
            input.read_in_every_branch(&read);
            return Ok(input);
        };
        let all = self.node(semi_join_node.related_all(), None)?;
        let related_visible = semi_join_node.related_visible();
        let visible = self
            .shared
            .of(related_visible, || self.node(related_visible, None))?;
        Ok(semi_join(
            input,
            all,
            visible,
            semi_join_node.on(),
            semi_join_node.temporal(),
        ))
    }
}

/// The input of `node` when it is a row node: a `Filter`, `ShiftedFilter`, `RowPolicy` or
/// `SemiJoin`.
fn row_node_input(node: &PlanNode) -> Option<&PlanNode> {
    match node.operation() {
        Operation::Filter { input, .. } | Operation::ShiftedFilter { input, .. } => Some(input),
        Operation::RowPolicy(row_policy) => Some(row_policy.input()),
        Operation::SemiJoin(semi_join_node) => Some(semi_join_node.input()),
        _ => None,
    }
}

/// The columns a `Filter`, a `RowPolicy` or a `ShiftedFilter` reads: its predicate, and the
/// column of its shifted range (E4-8.4); none for another operation.
fn filter_columns(operation: &Operation) -> Vec<&str> {
    match operation {
        Operation::Filter { predicate, .. } => columns_read(predicate),
        Operation::RowPolicy(row_policy) => columns_read(row_policy.predicate()),
        Operation::ShiftedFilter {
            predicate, range, ..
        } => {
            let mut columns = columns_read(&range.column);
            if let Some(predicate) = predicate {
                columns.extend(columns_read(predicate));
            }
            columns
        }
        _ => Vec::new(),
    }
}
