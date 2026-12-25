//! The `Filter`, `Deduplicate` and `Aggregate` nodes of a branch (E4-4), and the `Project`
//! of its expression dimensions.

use menura_model::expression::Expression;
use menura_representations::logical_plan::{
    AggregateComponent, NamedExpression, Operation, OutputSchema, PlanNode,
};
use menura_representations::names::ColumnName;
use menura_representations::non_empty::NonEmpty;
use menura_representations::origin::Origin;

use crate::columns::column_reference;
use crate::dimensions::{ComputedDimensions, at};
use crate::error::PlanError;
use crate::typing::typed_column;

/// The `Filter` of `input` by `predicate`: it keeps the input's schema.
pub(crate) fn filter(input: PlanNode, predicate: Expression, origin: Origin) -> PlanNode {
    PlanNode::filter(input, predicate, origin)
}

/// The `Project` of `input` that passes every column of `input` through, in order, then
/// computes the expression dimensions of `computed`. Its origin is the query, so the literals
/// written in those dimensions are bound parameters (E6-4.2).
///
/// # Errors
///
/// An internal error for a column with an empty name, or a dimension the plan cannot type.
pub(crate) fn compute_dimensions(
    input: PlanNode,
    computed: &ComputedDimensions,
) -> Result<PlanNode, PlanError> {
    let fail = |violation| at(violation, &computed.origin);
    let mut expressions = Vec::new();
    let mut columns = input.schema().columns().to_vec();
    for column in input.schema().columns() {
        expressions.push(NamedExpression {
            name: column.name.clone(),
            expression: column_reference(column.name.as_str()).map_err(fail)?,
            derived: None,
        });
    }
    for dimension in &computed.expressions {
        columns.push(
            typed_column(
                dimension.name.clone(),
                &dimension.expression,
                input.schema(),
            )
            .map_err(fail)?,
        );
        expressions.push(dimension.clone());
    }
    PlanNode::new(
        Operation::Project {
            input: Box::new(input),
            expressions,
        },
        OutputSchema::new(columns),
        Origin::Query(computed.origin.clone()),
    )
    .map_err(PlanError::from)
}

/// The `Deduplicate` of `input` that keeps one row per (`keys` values, `identity`) pair
/// (E4-4.0e, E4-4.0f): its group is the key expressions, after time-grain truncation. It
/// keeps the input's schema.
pub(crate) fn deduplicate(
    input: PlanNode,
    keys: &[NamedExpression],
    identity: ColumnName,
    origin: Origin,
) -> PlanNode {
    PlanNode::deduplicate(
        input,
        keys.iter().map(|key| key.expression.clone()).collect(),
        NonEmpty::one(identity),
        origin,
    )
}

/// The `Aggregate` of `input` keyed by `keys`, with `components` (E4-4.0g).
pub(crate) fn aggregate(
    input: PlanNode,
    keys: Vec<NamedExpression>,
    components: Vec<AggregateComponent>,
    origin: &Origin,
) -> Result<PlanNode, PlanError> {
    let fail = |violation| PlanError::invariant(violation, origin);
    let mut columns = Vec::new();
    for key in &keys {
        columns
            .push(typed_column(key.name.clone(), &key.expression, input.schema()).map_err(fail)?);
    }
    for component in &components {
        let expression = component_expression(component);
        columns
            .push(typed_column(component.name.clone(), &expression, input.schema()).map_err(fail)?);
    }
    PlanNode::new(
        Operation::Aggregate {
            input: Box::new(input),
            keys,
            components,
        },
        OutputSchema::new(columns),
        origin.clone(),
    )
    .map_err(PlanError::from)
}

/// The aggregate expression of `component`.
pub(crate) fn component_expression(component: &AggregateComponent) -> Expression {
    Expression::Aggregate {
        call: component.call.clone(),
        filter: component.filter.clone().map(Box::new),
    }
}
