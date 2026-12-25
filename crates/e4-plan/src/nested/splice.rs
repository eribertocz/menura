//! A nested query read where a `Scan` would be read (SQN-4.6, SQN-4.8).

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Literal, ScalarFunction};
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{
    NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn,
};
use menura_representations::names::ColumnName;

use super::walk::map_inputs;
use crate::columns::column_reference;
use crate::error::{InvariantViolation, PlanError};
use crate::stitch::empty_value;

/// The fields of a virtual dataset and the plan of the nested query it stands for.
#[derive(Debug, Clone, Copy)]
pub struct NestedRead<'read> {
    /// The virtual dataset.
    pub dataset: &'read NormalizedName,
    /// Its fields, one per visible output column of `plan`, in order.
    pub fields: &'read [NormalizedName],
    /// The plan of the nested query.
    pub plan: &'read PlanNode,
    /// For a scalar subquery read through a left join: the field of its value, whose NULL for
    /// an outer row with no match is replaced by the empty-input value of its component
    /// (SQN-4.8, E4-8.7).
    pub scalar_value: Option<&'read NormalizedName>,
}

/// `plan` with every `Scan` of the virtual dataset of `read` replaced by the plan of its
/// nested query, renamed to the columns of the `Scan` (SQN-4.6); for a scalar subquery, the
/// `RelationJoin` that reads it is followed by a `Project` that gives its value the empty-input
/// value of its component when no row matched (SQN-4.8).
///
/// # Errors
///
/// An internal error when a `Scan` column names no field of the virtual dataset.
pub fn splice(plan: &PlanNode, read: NestedRead<'_>) -> Result<PlanNode, PlanError> {
    if let Operation::Scan { dataset, .. } = plan.operation() {
        if dataset == read.dataset {
            return renamed(plan, read);
        }
        return Ok(plan.clone());
    }
    let reads_scalar = match plan.operation() {
        Operation::RelationJoin { right, .. } => is_scan_of(right, read.dataset),
        _ => false,
    };
    let spliced = map_inputs(plan, &mut |input| splice(input, read))?;
    match read.scalar_value {
        Some(value) if reads_scalar => with_empty_value(spliced, read, value),
        _ => Ok(spliced),
    }
}

/// Whether `node` is the `Scan` of `dataset`.
fn is_scan_of(node: &PlanNode, dataset: &NormalizedName) -> bool {
    matches!(node.operation(), Operation::Scan { dataset: read, .. } if read == dataset)
}

/// The plan of `read` renamed to the columns of `scan`, a `Scan` of its virtual dataset: each
/// column has the type of the output column it reads. A `Scan` that reads no column, as
/// `COUNT(*)` alone does, is the plan of `read` as it is: only its rows are read.
fn renamed(scan: &PlanNode, read: NestedRead<'_>) -> Result<PlanNode, PlanError> {
    if scan.schema().columns().is_empty() {
        return Ok(read.plan.clone());
    }
    let fail = |violation| PlanError::invariant(violation, scan.origin());
    let inner = read.plan.schema().columns();
    let mut expressions = Vec::new();
    let mut columns = Vec::new();
    for column in scan.schema().columns() {
        let source = field_position(read.fields, column.name.as_str())
            .and_then(|position| inner.get(position))
            .ok_or_else(|| fail(InvariantViolation::UnknownDataset))?;
        expressions.push(NamedExpression {
            name: column.name.clone(),
            expression: column_reference(source.name.as_str()).map_err(fail)?,
            derived: None,
        });
        columns.push(SchemaColumn {
            name: column.name.clone(),
            ..source.clone()
        });
    }
    PlanNode::new(
        Operation::Project {
            input: Box::new(read.plan.clone()),
            expressions,
        },
        OutputSchema::new(columns),
        scan.origin().clone(),
    )
    .map_err(PlanError::from)
}

/// The position among `fields` of the field a `Scan` column named `column` reads: the column
/// is the field's name, after the prefix of a join instance (E6-4.12).
fn field_position(fields: &[NormalizedName], column: &str) -> Option<usize> {
    fields
        .iter()
        .enumerate()
        .filter(|(_, field)| column.ends_with(field.as_str()))
        .max_by_key(|(_, field)| field.as_str().len())
        .map(|(position, _)| position)
}

/// `join`, a `RelationJoin` that reads the scalar subquery of `read`, followed by a `Project`
/// that replaces the NULL of its value column `value` by the empty-input value of its
/// component, when it has one (SQN-4.8, E4-8.7).
fn with_empty_value(
    join: PlanNode,
    read: NestedRead<'_>,
    value: &NormalizedName,
) -> Result<PlanNode, PlanError> {
    let Some(empty) = scalar_empty_value(read) else {
        return Ok(join);
    };
    let fail = |violation| PlanError::invariant(violation, join.origin());
    let wanted = normalize_unquoted_identifier(value.as_str());
    let mut expressions = Vec::new();
    let mut columns = Vec::new();
    for column in join.schema().columns() {
        let reference = column_reference(column.name.as_str()).map_err(fail)?;
        let is_value = column.name.as_str().ends_with(&wanted);
        let expression = if is_value {
            Expression::Function {
                function: ScalarFunction::Coalesce,
                arguments: vec![reference, Expression::Literal(empty.clone())],
            }
        } else {
            reference
        };
        expressions.push(NamedExpression {
            name: column.name.clone(),
            expression,
            derived: None,
        });
        columns.push(SchemaColumn {
            nullable: column.nullable && !is_value,
            ..column.clone()
        });
    }
    let origin = join.origin().clone();
    PlanNode::new(
        Operation::Project {
            input: Box::new(join),
            expressions,
        },
        OutputSchema::new(columns),
        origin,
    )
    .map_err(PlanError::from)
}

/// The empty-input value of the value of the scalar subquery of `read`: that of the
/// component its value column reads, when it reads one directly (E4-8.7).
fn scalar_empty_value(read: NestedRead<'_>) -> Option<Literal> {
    let position = read
        .fields
        .iter()
        .position(|field| Some(field) == read.scalar_value)?;
    let column = read.plan.schema().columns().get(position)?.name.clone();
    component_empty_value(read.plan, &column)
}

/// The empty-input value of the component the column `column` of `node` reads, through
/// `Project`, `Stitch` and `Aggregate` nodes.
fn component_empty_value(node: &PlanNode, column: &ColumnName) -> Option<Literal> {
    match node.operation() {
        Operation::Project { input, expressions } => {
            let expression = expressions.iter().find(|named| &named.name == column)?;
            let Expression::Reference(reference) = &expression.expression else {
                return None;
            };
            component_empty_value(input, &ColumnName::new(reference.name.text()))
        }
        Operation::Stitch { columns, .. } => columns
            .iter()
            .find(|stitched| &stitched.name == column)
            .and_then(|stitched| stitched.empty_value.clone()),
        Operation::Aggregate { components, .. } => components
            .iter()
            .find(|component| &component.name == column)
            .and_then(|component| empty_value(&component.call).ok().flatten()),
        Operation::Sort { input, .. } | Operation::Limit { input, .. } => {
            component_empty_value(input, column)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::common::LogicalType;
    use menura_model::expression::{Expression, IntegerLiteral, Literal};
    use menura_model::internal_model::NormalizedName;
    use menura_representations::logical_plan::{
        NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn, StitchColumn,
    };
    use menura_representations::names::ColumnName;
    use menura_representations::origin::{Origin, QueryLocation};

    use super::component_empty_value;

    fn node(operation: Operation, column: &str) -> PlanNode {
        PlanNode::new(
            operation,
            OutputSchema::new(vec![SchemaColumn {
                name: ColumnName::new(column),
                logical_type: LogicalType::Text,
                nullable: true,
            }]),
            Origin::Query(QueryLocation::new("/query", None)),
        )
        .expect("a valid plan node")
    }

    fn zero() -> Literal {
        Literal::Integer(IntegerLiteral::new("0").unwrap())
    }

    fn stitched() -> PlanNode {
        let scan = node(
            Operation::Scan {
                dataset: NormalizedName::new("EMP"),
                row_identity: None,
            },
            "value",
        );
        node(
            Operation::Stitch {
                branches: vec![scan],
                keys: Vec::new(),
                columns: vec![StitchColumn {
                    name: ColumnName::new("value"),
                    branch: 0,
                    empty_value: Some(zero()),
                }],
            },
            "value",
        )
    }

    #[test]
    fn e4_8_7_the_empty_value_of_a_stitched_component_is_read_through_sort_and_limit() {
        let sort = node(
            Operation::Sort {
                input: Box::new(stitched()),
                items: Vec::new(),
            },
            "value",
        );
        let limit = node(
            Operation::Limit {
                input: Box::new(sort),
                rows: 1,
            },
            "value",
        );
        assert_eq!(
            component_empty_value(&limit, &ColumnName::new("value")),
            Some(zero())
        );
        assert_eq!(
            component_empty_value(&limit, &ColumnName::new("other")),
            None
        );
    }

    #[test]
    fn e4_8_7_a_computed_column_has_no_empty_value() {
        let project = node(
            Operation::Project {
                input: Box::new(stitched()),
                expressions: vec![NamedExpression {
                    name: ColumnName::new("doubled"),
                    expression: Expression::Literal(zero()),
                    derived: None,
                }],
            },
            "doubled",
        );
        assert_eq!(
            component_empty_value(&project, &ColumnName::new("doubled")),
            None
        );
        let scan = node(
            Operation::Scan {
                dataset: NormalizedName::new("EMP"),
                row_identity: None,
            },
            "value",
        );
        assert_eq!(
            component_empty_value(&scan, &ColumnName::new("value")),
            None
        );
    }
}
