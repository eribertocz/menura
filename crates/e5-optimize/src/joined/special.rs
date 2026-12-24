//! The branches of a SQL-form query with a join whose nodes above the joined rows E5 keeps as
//! E4 built them (SQJ-7.10): a semi-additive branch, whose `Snapshot`, `Population` and
//! recomposition read the deduplicated rows of its measured instance (SQJ-5.8), and a branch of
//! a context or window query, whose `ToDate` or `Window` precedes its `Deduplicate` (SQJ-5.9).
//! E5-3.1 to E5-3.3 still apply to them: their joined rows and their `Deduplicate` are replaced
//! wherever they are read.

use menura_model::expression::{Expression, Literal};
use menura_representations::logical_plan::{Operation, PlanNode};

use super::branch::Deduplication;
use crate::column_reads::{ColumnNames, add_operation_reads};
use crate::plan_inputs::map_inputs;

/// The nodes of a special branch that E5 keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Special {
    /// The branch as E4 built it, from its `Aggregate` down.
    node: PlanNode,
    /// The node of `node` that reads the joined rows, as E4 built it: the `Deduplicate` of the
    /// measured instance, read once or several times.
    reader: PlanNode,
    /// The `ToDate` or `Window` between that `Deduplicate` and the joined rows, if any.
    step: Option<PlanNode>,
}

/// The parts of a branch `Aggregate` E5 takes apart: its `Deduplicate`, the joined rows, and
/// the nodes it keeps when the branch is special.
pub(super) struct BranchInput {
    pub(super) deduplication: Option<Deduplication>,
    pub(super) shared: PlanNode,
    pub(super) special: Option<Special>,
}

/// The parts of the branch `node`, an `Aggregate` over `input`: an ordinary branch reads the
/// joined rows directly or through its `Deduplicate`; a semi-additive branch reads them through
/// its `Snapshot` (SQJ-5.8), and a branch of a context or window query through its
/// `Deduplicate` and its `ToDate` or `Window` (SQJ-5.9).
pub(super) fn branch_input(node: &PlanNode, input: &PlanNode) -> BranchInput {
    let (reader, kept) = match input.operation() {
        Operation::Snapshot { input: read, .. } => (read.as_ref(), true),
        _ => (input, false),
    };
    let Operation::Deduplicate {
        input: rows,
        group,
        identity,
    } = reader.operation()
    else {
        return BranchInput {
            deduplication: None,
            shared: input.clone(),
            special: None,
        };
    };
    let deduplication = Some(Deduplication {
        group: group.clone(),
        identity: identity.clone(),
        origin: reader.origin().clone(),
    });
    let (shared, step) = match rows.operation() {
        Operation::ToDate { input: below, .. } | Operation::Window { input: below, .. } => {
            ((**below).clone(), Some((**rows).clone()))
        }
        _ => ((**rows).clone(), None),
    };
    let special = (kept || step.is_some()).then(|| Special {
        node: node.clone(),
        reader: reader.clone(),
        step,
    });
    BranchInput {
        deduplication,
        shared,
        special,
    }
}

impl Special {
    /// The branch over `shared`, the rewritten joined rows: its `ToDate` or `Window` over them,
    /// then its `Deduplicate` unless `deduplication` is `None`, read wherever E4 read its
    /// `Deduplicate`.
    pub(super) fn plan(
        &self,
        shared: &PlanNode,
        deduplication: Option<&Deduplication>,
    ) -> PlanNode {
        let rows = match &self.step {
            Some(step) => map_inputs(step, |index, input| match index {
                0 => shared.clone(),
                _ => input.clone(),
            }),
            None => shared.clone(),
        };
        let reader = match deduplication {
            Some(deduplication) => PlanNode::new(
                Operation::Deduplicate {
                    input: Box::new(rows.clone()),
                    group: deduplication.group.clone(),
                    identity: deduplication.identity.clone(),
                },
                rows.schema().clone(),
                deduplication.origin.clone(),
            ),
            None => rows,
        };
        replaced(&self.node, &self.reader, &reader)
    }

    /// The branch over `shared` reading no row (E5-3.6): its `Deduplicate` replaced by a
    /// `Filter` that keeps none.
    pub(super) fn folded(&self, shared: &PlanNode) -> PlanNode {
        let reader = PlanNode::new(
            Operation::Filter {
                input: Box::new(shared.clone()),
                predicate: Expression::Literal(Literal::Boolean(false)),
            },
            shared.schema().clone(),
            self.reader.origin().clone(),
        );
        replaced(&self.node, &self.reader, &reader)
    }

    /// Adds to `reads` the columns every node of the branch above its joined rows reads.
    pub(super) fn add_reads(&self, reads: &mut ColumnNames) {
        let mut pending = vec![&self.node];
        while let Some(node) = pending.pop() {
            add_operation_reads(node.operation(), reads);
            if node == &self.reader {
                if let Some(step) = &self.step {
                    add_operation_reads(step.operation(), reads);
                }
                continue;
            }
            pending.extend(node.inputs());
        }
    }
}

/// `node` with every node equal to `target` replaced by `replacement`.
pub(super) fn replaced(node: &PlanNode, target: &PlanNode, replacement: &PlanNode) -> PlanNode {
    if node == target {
        return replacement.clone();
    }
    map_inputs(node, |_, input| replaced(input, target, replacement))
}
