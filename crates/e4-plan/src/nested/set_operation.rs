//! The plan of a set operation (SQN-5.5): each operand followed by a `Project` that casts its
//! columns to the result types, under the output names of the first operand, then a
//! `Concatenate` for `UNION ALL` and a `SetOperation` for any other operator.

use menura_contracts::types::common::LogicalType;
use menura_representations::logical_plan::{
    NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn, SetOperator,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::{Origin, QueryLocation};

use crate::columns::column_reference;
use crate::error::{InvariantViolation, PlanError};

/// A set operation: its operator, its form and where it is written.
#[derive(Debug, Clone, Copy)]
pub struct SetOperationNode<'operation> {
    /// Its operator.
    pub operator: SetOperator,
    /// Whether it is the `ALL` form.
    pub all: bool,
    /// Where its operator is written.
    pub origin: &'operation QueryLocation,
}

/// The plan of `operation` over the plans `left` and `right` of its operands, whose result
/// columns have the types `types`: a column is nullable when it is nullable in either operand
/// (SQN-5.2).
///
/// # Errors
///
/// An internal error when an operand does not have one column per type.
pub fn set_operation(
    operation: SetOperationNode<'_>,
    left: &PlanNode,
    right: &PlanNode,
    types: &[LogicalType],
) -> Result<PlanNode, PlanError> {
    let origin = Origin::Query(operation.origin.clone());
    let names: Vec<_> = left
        .schema()
        .columns()
        .iter()
        .map(|column| column.name.clone())
        .collect();
    let left = cast(left, &names, types, &origin)?;
    let right = cast(right, &names, types, &origin)?;
    let columns = left
        .schema()
        .columns()
        .iter()
        .zip(right.schema().columns())
        .map(|(left_column, right_column)| SchemaColumn {
            name: left_column.name.clone(),
            logical_type: left_column.logical_type.clone(),
            nullable: left_column.nullable || right_column.nullable,
        })
        .collect();
    let node = if operation.operator == SetOperator::Union && operation.all {
        Operation::Concatenate {
            inputs: vec![left, right],
        }
    } else {
        Operation::SetOperation {
            kind: operation.operator,
            all: operation.all,
            left: Box::new(left),
            right: Box::new(right),
        }
    };
    PlanNode::new(node, OutputSchema::new(columns), origin).map_err(PlanError::from)
}

/// `plan` followed by a `Project` of each of its columns under the name `names` gives it, with
/// the type `types` gives it (SQN-5.5).
fn cast(
    plan: &PlanNode,
    names: &[ColumnName],
    types: &[LogicalType],
    origin: &Origin,
) -> Result<PlanNode, PlanError> {
    let columns = plan.schema().columns();
    if columns.len() != types.len() || names.len() != types.len() {
        return Err(PlanError::invariant(
            InvariantViolation::SetOperandWidth,
            origin,
        ));
    }
    let mut expressions = Vec::with_capacity(columns.len());
    let mut schema = Vec::with_capacity(columns.len());
    for ((column, name), logical_type) in columns.iter().zip(names).zip(types) {
        let expression = column_reference(column.name.as_str())
            .map_err(|violation| PlanError::invariant(violation, origin))?;
        expressions.push(NamedExpression {
            name: name.clone(),
            expression,
            derived: None,
        });
        schema.push(SchemaColumn {
            name: name.clone(),
            logical_type: logical_type.clone(),
            nullable: column.nullable,
        });
    }
    PlanNode::new(
        Operation::Project {
            input: Box::new(plan.clone()),
            expressions,
        },
        OutputSchema::new(schema),
        origin.clone(),
    )
    .map_err(PlanError::from)
}
