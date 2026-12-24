//! One branch of a SQL-form query with a join, taken apart: its `Aggregate`, its `Deduplicate`
//! when it has one, and the joined rows it reads (SQJ-5.1).

use menura_model::expression::{Expression, Literal};
use menura_representations::logical_plan::{
    AggregateComponent, NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::Origin;

use super::special::{BranchInput, Special, branch_input};

/// The `Deduplicate` of a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Deduplication {
    pub(super) group: Vec<Expression>,
    pub(super) identity: Vec<ColumnName>,
    pub(super) origin: Origin,
}

/// One branch: its keys and components, each with its column, its `Deduplicate`, and the
/// joined rows it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Branch {
    pub(super) keys: Vec<NamedExpression>,
    pub(super) key_columns: Vec<SchemaColumn>,
    pub(super) components: Vec<(AggregateComponent, SchemaColumn)>,
    pub(super) deduplication: Option<Deduplication>,
    /// The joined rows it reads, as E4 built them.
    pub(super) shared: PlanNode,
    /// Its origin.
    pub(super) origin: Origin,
    /// The positions in `FROM` of its measured instances: one, or several once merged
    /// (E5-3.4); none for the key branch.
    pub(super) relations: Vec<usize>,
    /// Whether E5-3.6 folded it into an empty input.
    pub(super) folded: bool,
    /// Its own joined rows, read in place of the rows every branch shares, once it reads a
    /// summary in place of the `FROM` relation (SQJ-7.8).
    pub(super) rows: Option<PlanNode>,
    /// The nodes above its joined rows that E5 keeps, for a semi-additive branch or a branch
    /// with a `ToDate` or a `Window` (SQJ-7.10).
    pub(super) special: Option<Special>,
}

impl Branch {
    /// The branch of the `Aggregate` `node`; `None` when `node` is not one.
    pub(crate) fn of(node: &PlanNode) -> Option<Self> {
        let Operation::Aggregate {
            input,
            keys,
            components,
        } = node.operation()
        else {
            return None;
        };
        let columns = node.schema().columns();
        let key_columns = columns.get(..keys.len())?.to_vec();
        let component_columns = columns.get(keys.len()..)?;
        let components = components
            .iter()
            .cloned()
            .zip(component_columns.iter().cloned())
            .collect();
        let BranchInput {
            deduplication,
            shared,
            special,
        } = branch_input(node, input);
        Some(Self {
            keys: keys.clone(),
            key_columns,
            components,
            deduplication,
            shared,
            origin: node.origin().clone(),
            relations: Vec::new(),
            folded: false,
            rows: None,
            special,
        })
    }

    /// The names of its component columns, in order.
    pub(crate) fn component_names(&self) -> Vec<ColumnName> {
        self.components
            .iter()
            .map(|(component, _)| component.name.clone())
            .collect()
    }

    /// The plan of the branch over `shared`, the rewritten joined rows, or over its own rows
    /// when it reads a summary (SQJ-7.8): its `Deduplicate` when it keeps one, then its
    /// `Aggregate`; over no row when it is folded (E5-3.6).
    pub(crate) fn plan(&self, shared: &PlanNode) -> PlanNode {
        let shared = self.rows.as_ref().unwrap_or(shared);
        if let Some(special) = &self.special {
            return if self.folded {
                special.folded(shared)
            } else {
                special.plan(shared, self.deduplication.as_ref())
            };
        }
        let schema = shared.schema().clone();
        let input = if self.folded {
            PlanNode::new(
                Operation::Filter {
                    input: Box::new(shared.clone()),
                    predicate: Expression::Literal(Literal::Boolean(false)),
                },
                schema,
                self.origin.clone(),
            )
        } else if let Some(deduplication) = &self.deduplication {
            PlanNode::new(
                Operation::Deduplicate {
                    input: Box::new(shared.clone()),
                    group: deduplication.group.clone(),
                    identity: deduplication.identity.clone(),
                },
                schema,
                deduplication.origin.clone(),
            )
        } else {
            shared.clone()
        };
        let mut columns = self.key_columns.clone();
        columns.extend(self.components.iter().map(|(_, column)| column.clone()));
        PlanNode::new(
            Operation::Aggregate {
                input: Box::new(input),
                keys: self.keys.clone(),
                components: self
                    .components
                    .iter()
                    .map(|(component, _)| component.clone())
                    .collect(),
            },
            OutputSchema::new(columns),
            self.origin.clone(),
        )
    }
}
