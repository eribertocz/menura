//! The lineage of every node of a logical plan, computed from its inputs (E4-3).

mod joins;

use menura_model::expression::Expression;
use menura_representations::logical_plan::{
    AggregateComponent, LookupColumn, NamedExpression, Operation, PlanNode, RankColumn,
    StitchColumn,
};
use menura_representations::names::{ColumnName, ColumnPrefix};

use super::provenance::{ColumnProvenance, NodeLineage, Provenance};
use super::references::{columns_read, component_columns};
use super::scan::Sources;
use crate::compile::InternalError;
use joins::{join, relation_join, semi_join};

impl Sources<'_> {
    /// The lineage of `node`, whose `Scan` columns are under `prefix` when it is the right
    /// input of a `Join`, or the input of a `Filter`, `RowPolicy` or `SemiJoin` that is
    /// (E6-4.12).
    ///
    /// # Errors
    ///
    /// An [`InternalError`] for an element the plan names and its inputs do not have.
    pub(super) fn node(
        &self,
        node: &PlanNode,
        prefix: Option<&ColumnPrefix>,
    ) -> Result<NodeLineage, InternalError> {
        match node.operation() {
            Operation::Scan {
                dataset,
                row_identity,
            } => self.scan(node, dataset, row_identity.as_ref(), prefix),
            Operation::Join { .. } => self.join(node, prefix),
            Operation::RelationJoin { .. } => self.relation_join(node, prefix),
            Operation::Rank { input, rankings } => Ok(ranked(self.node(input, None)?, rankings)),
            Operation::Filter { .. }
            | Operation::ShiftedFilter { .. }
            | Operation::RowPolicy(_)
            | Operation::SemiJoin(_) => self.row_nodes(node, prefix),
            Operation::ToDate { .. } | Operation::Window { .. } => {
                self.repeated_to_date(node, prefix)
            }
            Operation::Deduplicate { input, .. }
            | Operation::Sort { input, .. }
            | Operation::Limit { input, .. } => self.node(input, None),
            Operation::Aggregate {
                input,
                keys,
                components,
            } => Ok(aggregate(self.node(input, None)?, keys, components)),
            Operation::Project { input, expressions } => {
                Ok(project(self.node(input, None)?, expressions))
            }
            Operation::Stitch {
                branches,
                keys,
                columns,
            } => {
                let branches = branches
                    .iter()
                    .map(|branch| self.node(branch, None))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(stitch(branches, keys, columns))
            }
            Operation::Lookup { .. } => self.lookup(node),
            Operation::Population { .. } | Operation::Snapshot { .. } => self.semi_additive(node),
            Operation::Periods { .. } => Ok(reads_nothing(node)),
            Operation::PeriodRange { .. } | Operation::FullJoin { .. } => Err(InternalError::new(
                "core",
                "a compiled plan holds an operation of the integrity checks",
            )),
        }
    }

    /// The lineage of the `ToDate` or `Window` `node`: its period comes from the time value it
    /// reads (E4-3.15, WIN-6.2). The result rows a `Window` reads its periods from select
    /// periods of that same time dimension and bring no other value.
    fn repeated_to_date(
        &self,
        node: &PlanNode,
        prefix: Option<&ColumnPrefix>,
    ) -> Result<NodeLineage, InternalError> {
        let (Operation::ToDate {
            input,
            dimension,
            period,
            ..
        }
        | Operation::Window {
            input,
            dimension,
            period,
            ..
        }) = node.operation()
        else {
            return Err(InternalError::new(
                "core",
                "a to-date lineage over another node",
            ));
        };
        let mut lineage = self.node(input, prefix)?;
        let read = lineage.provenance_of([dimension.as_str()]);
        lineage.read_in_every_branch(&read);
        lineage.columns.insert(period.as_str().to_owned(), read);
        Ok(lineage)
    }

    /// The lineage of the `Lookup` `node`.
    fn lookup(&self, node: &PlanNode) -> Result<NodeLineage, InternalError> {
        let Operation::Lookup {
            result,
            value,
            columns,
            ..
        } = node.operation()
        else {
            return Err(InternalError::new(
                "core",
                "a lookup lineage over another node",
            ));
        };
        Ok(lookup(
            self.node(result, None)?,
            self.node(value, None)?,
            columns,
        ))
    }

    /// The lineage of the `Join` `node`, whose left `Scan` columns are under `prefix`.
    fn join(
        &self,
        node: &PlanNode,
        prefix: Option<&ColumnPrefix>,
    ) -> Result<NodeLineage, InternalError> {
        let Operation::Join {
            left,
            right,
            relationship,
            on,
            temporal,
            right_prefix,
            ..
        } = node.operation()
        else {
            return Err(InternalError::new(
                "core",
                "a join lineage over another node",
            ));
        };
        let left = self.node(left, prefix)?;
        let right = self.node(right, Some(right_prefix))?;
        Ok(join(left, right, relationship, on, temporal.as_ref()))
    }

    /// The lineage of the `RelationJoin` `node` of a SQL-form query with a join, whose left
    /// `Scan` columns are under `prefix` (SQJ-6.2).
    fn relation_join(
        &self,
        node: &PlanNode,
        prefix: Option<&ColumnPrefix>,
    ) -> Result<NodeLineage, InternalError> {
        let Operation::RelationJoin {
            left,
            right,
            condition,
            relationships,
            right_prefix,
            ..
        } = node.operation()
        else {
            return Err(InternalError::new(
                "core",
                "a relation join lineage over another node",
            ));
        };
        let left = self.node(left, prefix)?;
        let right = self.node(right, Some(right_prefix))?;
        let followed = relationships
            .iter()
            .map(|followed| followed.relationship.clone());
        Ok(relation_join(
            left,
            right,
            followed.collect(),
            &condition.as_ref().map(columns_read).unwrap_or_default(),
        ))
    }

    /// The lineage of the chain of row nodes that ends at `node`: the `Filter`,
    /// `ShiftedFilter`, `RowPolicy` and `SemiJoin` nodes stacked on one another, each the input
    /// of the next, whose first input's `Scan` columns are under `prefix`. The chain is walked
    /// down its inputs, then each node is applied from the first, so that a long chain, such
    /// as the `SemiJoin` nodes of many propagated policies (E4-6.5), takes no stack in its
    /// length.
    fn row_nodes(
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

/// A node whose columns read no column: every column has an empty provenance.
pub(super) fn reads_nothing(node: &PlanNode) -> NodeLineage {
    let mut lineage = NodeLineage::default();
    for column in node.schema().columns() {
        lineage
            .columns
            .insert(column.name.as_str().to_owned(), Provenance::default());
    }
    lineage
}

/// `Aggregate`: each key derives from the columns its expression reads, each component from
/// those of its call and filter.
fn aggregate(
    mut input: NodeLineage,
    keys: &[NamedExpression],
    components: &[AggregateComponent],
) -> NodeLineage {
    let mut columns = ColumnProvenance::new();
    for key in keys {
        let read = input.provenance_of(columns_read(&key.expression));
        columns.insert(key.name.as_str().to_owned(), read);
    }
    for component in components {
        let names = component_columns(component);
        columns.insert(
            component.name.as_str().to_owned(),
            input.provenance_of(names),
        );
    }
    input.columns = columns;
    input
}

/// `Rank`: the columns of `input`, then the rank columns. A rank column's lineage is that of
/// the outputs it reads (RNK-6.6), which the lineage entries compute; here it derives from
/// nothing, so the `Filter` of the `keep` values changes no other column's lineage.
fn ranked(mut input: NodeLineage, rankings: &[RankColumn]) -> NodeLineage {
    for ranking in rankings {
        input
            .columns
            .insert(ranking.name.as_str().to_owned(), Provenance::default());
    }
    input
}

/// `Project`: each column derives from the columns its expression reads.
fn project(mut input: NodeLineage, expressions: &[NamedExpression]) -> NodeLineage {
    let columns = expressions
        .iter()
        .map(|named| {
            (
                named.name.as_str().to_owned(),
                input.provenance_of(columns_read(&named.expression)),
            )
        })
        .collect();
    input.columns = columns;
    input
}

/// `Stitch`: each key derives from the key of every branch, each component column from the
/// branch that computes it; what each branch reads becomes that branch's reads (PLN-4.8).
fn stitch(
    branches: Vec<NodeLineage>,
    keys: &[ColumnName],
    columns: &[StitchColumn],
) -> NodeLineage {
    let mut lineage = NodeLineage::default();
    for key in keys {
        let mut provenance = Provenance::default();
        for (position, branch) in branches.iter().enumerate() {
            provenance.absorb(&branch.provenance_of([key.as_str()]));
            provenance.branches.insert(position);
        }
        lineage.columns.insert(key.as_str().to_owned(), provenance);
    }
    for column in columns {
        let mut provenance = branches
            .get(column.branch)
            .map(|branch| branch.provenance_of([column.name.as_str()]))
            .unwrap_or_default();
        provenance.branches.insert(column.branch);
        lineage
            .columns
            .insert(column.name.as_str().to_owned(), provenance);
    }
    for branch in branches {
        let mut reads = branch.shared;
        for nested in branch.branches {
            reads.absorb(nested);
        }
        lineage.branches.push(reads);
    }
    lineage
}

/// `Lookup(result, value)`: the columns of `result`, then each attached column from the
/// context column it copies. The branches of the context query follow those of the result
/// rows (E4-8.8), so the branches of `value` are numbered after those of `result` (PLN-4.8).
fn lookup(result: NodeLineage, value: NodeLineage, columns: &[LookupColumn]) -> NodeLineage {
    let mut lineage = with_branches(result);
    let value = with_branches(value);
    let offset = lineage.branches.len();
    for column in columns {
        let mut provenance = value.provenance_of([column.value.as_str()]);
        provenance.branches = provenance
            .branches
            .iter()
            .map(|branch| branch + offset)
            .collect();
        lineage
            .columns
            .insert(column.name.as_str().to_owned(), provenance);
    }
    lineage.branches.extend(value.branches);
    lineage
}

/// `lineage` with its branches explicit: a plan part without a `Stitch` is its one branch,
/// which reads what the part reads in every branch, and every column comes from it.
fn with_branches(mut lineage: NodeLineage) -> NodeLineage {
    if lineage.branches.is_empty() {
        lineage.branches.push(std::mem::take(&mut lineage.shared));
        for provenance in lineage.columns.values_mut() {
            provenance.branches.insert(0);
        }
    }
    lineage
}

/// The provenance of every column `expressions` read in `lineage`.
pub(super) fn read_by<'expression>(
    lineage: &NodeLineage,
    expressions: impl IntoIterator<Item = &'expression Expression>,
) -> Provenance {
    let mut provenance = Provenance::default();
    for expression in expressions {
        provenance.absorb(&lineage.provenance_of(columns_read(expression)));
    }
    provenance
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
