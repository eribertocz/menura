//! Helpers that read a logical plan.

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::logical_plan::{Operation, PlanNode, SchemaColumn};
use menura_representations::names::ColumnName;

/// The name of the operation of `node`.
pub(crate) fn kind(node: &PlanNode) -> &'static str {
    match node.operation() {
        Operation::Scan { .. } => "Scan",
        Operation::Join { .. } => "Join",
        Operation::RelationJoin { .. } => "RelationJoin",
        Operation::Filter { .. } => "Filter",
        Operation::ShiftedFilter { .. } => "ShiftedFilter",
        Operation::SemiJoin(_) => "SemiJoin",
        Operation::RowPolicy(_) => "RowPolicy",
        Operation::Deduplicate { .. } => "Deduplicate",
        Operation::Aggregate { .. } => "Aggregate",
        Operation::Population { .. } => "Population",
        Operation::Periods { .. } => "Periods",
        Operation::Snapshot { .. } => "Snapshot",
        Operation::Stitch { .. } => "Stitch",
        Operation::Concatenate { .. } => "Concatenate",
        Operation::SetOperation { .. } => "SetOperation",
        Operation::Distinct { .. } => "Distinct",
        Operation::WindowFunctions { .. } => "WindowFunctions",
        Operation::Lookup { .. } => "Lookup",
        Operation::ToDate { .. } => "ToDate",
        Operation::Window { .. } => "Window",
        Operation::Project { .. } => "Project",
        Operation::Rank { .. } => "Rank",
        Operation::Sort { .. } => "Sort",
        Operation::Limit { .. } => "Limit",
        Operation::PeriodRange { .. } => "PeriodRange",
        Operation::FullJoin { .. } => "FullJoin",
    }
}

/// The nodes from `plan` down to its `Scan`, following the first input.
pub(crate) fn chain(plan: &PlanNode) -> Vec<&PlanNode> {
    let mut nodes = Vec::new();
    let mut node = Some(plan);
    while let Some(current) = node {
        nodes.push(current);
        node = current.inputs().first().copied();
    }
    nodes
}

/// The operation names of [`chain`].
pub(crate) fn kinds(plan: &PlanNode) -> Vec<&'static str> {
    chain(plan).into_iter().map(kind).collect()
}

/// The first node of `kind` in [`chain`].
pub(crate) fn node<'plan>(plan: &'plan PlanNode, wanted: &str) -> &'plan PlanNode {
    chain(plan)
        .into_iter()
        .find(|candidate| kind(candidate) == wanted)
        .expect("a node of that kind")
}

/// Every node of `kind` in [`chain`], from the top.
pub(crate) fn nodes<'plan>(plan: &'plan PlanNode, wanted: &str) -> Vec<&'plan PlanNode> {
    chain(plan)
        .into_iter()
        .filter(|candidate| kind(candidate) == wanted)
        .collect()
}

/// The predicate of a `Filter`.
pub(crate) fn predicate(filter: &PlanNode) -> &Expression {
    match filter.operation() {
        Operation::Filter { predicate, .. } => predicate,
        Operation::RowPolicy(row_policy) => row_policy.predicate(),
        _ => panic!("not a Filter or a RowPolicy"),
    }
}

/// The names of the schema of `node`.
pub(crate) fn column_names(node: &PlanNode) -> Vec<&str> {
    node.schema()
        .columns()
        .iter()
        .map(|column| column.name.as_str())
        .collect()
}

/// A schema column.
pub(crate) fn column(name: &str, logical_type: LogicalType, nullable: bool) -> SchemaColumn {
    SchemaColumn {
        name: ColumnName::new(name),
        logical_type,
        nullable,
    }
}

/// The unqualified reference to the column `name`.
pub(crate) fn column_reference(name: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: None,
        name: Identifier::delimited(name).expect("a column name"),
    })
}
