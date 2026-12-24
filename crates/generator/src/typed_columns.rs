//! The value of a column as its type in a node: cast to it (E6-4.5, E6-7.9), or sorted as the
//! dialect sorts it (E6-4.8, E6-7.14).

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_model::expression::Literal;
use menura_representations::logical_plan::{OutputSchema, PlanNode, SortItem};

use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::steps::error;

/// `"column" ASC NULLS FIRST`: the NULL order is always written (E6-4.8, E6-7.15), and the
/// value sorted as `dialect` sorts the column's type (E6-7.14).
pub(crate) fn sort_term(
    dialect: &dyn Dialect,
    node: &PlanNode,
    input: &OutputSchema,
    item: &SortItem,
) -> Result<String, GenerateError> {
    let Some(column) = input
        .columns()
        .iter()
        .find(|column| column.name == item.column)
    else {
        return Err(error(InvariantViolation::UnknownColumn, node));
    };
    let direction = match item.direction {
        Direction::Asc => "ASC",
        Direction::Desc => "DESC",
    };
    let nulls = match item.nulls {
        NullsOrder::First => "NULLS FIRST",
        NullsOrder::Last => "NULLS LAST",
    };
    Ok(dialect.sort_terms(
        &quote(item.column.as_str()),
        &column.logical_type,
        direction,
        nulls,
    ))
}

/// `value` cast to the type of the column `name` of `node`, as `dialect` casts it (E6-4.5,
/// E6-7.9).
pub(crate) fn cast_column(
    dialect: &dyn Dialect,
    node: &PlanNode,
    name: &str,
    value: &str,
) -> Result<String, GenerateError> {
    let column = node
        .schema()
        .columns()
        .iter()
        .find(|column| column.name.as_str() == name)
        .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
    dialect
        .cast(value, &column.logical_type)
        .ok_or_else(|| error(InvariantViolation::UnsupportedType, node))
}

/// The literal `literal` cast to the type of the column `name` of `node`: the empty-input
/// value of a lookup or stitched column.
pub(crate) fn cast_literal(
    dialect: &dyn Dialect,
    node: &PlanNode,
    name: &str,
    literal: &Literal,
) -> Result<String, GenerateError> {
    let value = dialect
        .literal(literal)
        .ok_or_else(|| error(InvariantViolation::UnsupportedType, node))?;
    cast_column(dialect, node, name, &value)
}
