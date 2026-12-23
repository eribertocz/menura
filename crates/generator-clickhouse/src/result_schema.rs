//! The result schema (PLN-1): the columns of the final node, with their roles from the query
//! and their names under its result binding (QRY-8), and the items of the outermost `SELECT`,
//! which name each result column by its result name (E6-4.16).

use menura_contracts::types::compiled_plan::{ColumnRole, ResultColumn};
use menura_representations::bound_query::BoundQuery;
use menura_representations::columns::OutputColumn;
use menura_representations::logical_plan::PlanNode;

use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::types::column_type;

/// The output columns of `plan`, the final node, whose columns are the outputs in output order:
/// each name and `expression` is the result name at the same position (QRY-8.1, QRY-8.3), each
/// role that of the query column at the same position, and the rank outputs that follow them
/// have `role: rank` (RNK-6.7).
pub(crate) fn result_schema(
    plan: &PlanNode,
    query: &BoundQuery,
) -> Result<Vec<ResultColumn>, GenerateError> {
    let error = |violation| GenerateError::new(violation, plan.origin());
    let columns = plan.schema().columns();
    let roles: Vec<ColumnRole> = query
        .columns()
        .iter()
        .map(|output| match output {
            OutputColumn::Dimension(_) => ColumnRole::Dimension,
            OutputColumn::Metric(_) => ColumnRole::Metric,
        })
        .chain(query.rankings().iter().map(|_| ColumnRole::Rank))
        .collect();
    let names = query.result_names();
    if columns.len() != roles.len() || columns.len() != names.len() {
        return Err(error(InvariantViolation::ResultColumnMismatch));
    }
    columns
        .iter()
        .zip(roles)
        .zip(names)
        .map(|((column, role), name)| {
            Ok(ResultColumn {
                name: name.name,
                role,
                logical_type: column.logical_type.clone(),
                physical_type: column_type(&column.logical_type, column.nullable)
                    .ok_or_else(|| error(InvariantViolation::UnsupportedType))?,
                nullable: column.nullable,
                expression: name.expression,
            })
        })
        .collect()
}

/// The items of the outermost `SELECT` over `plan`, the final node: each column named by its
/// result name (E6-4.16), renamed only when its name in the plan differs, so that equal result
/// names never make a reference of the statement ambiguous (QRY-8.1).
///
/// # Errors
///
/// An internal error when `plan` does not output one column per result name of `query`.
pub(crate) fn output_items(
    plan: &PlanNode,
    query: &BoundQuery,
) -> Result<Vec<String>, GenerateError> {
    let columns = plan.schema().columns();
    let names = query.result_names();
    if columns.len() != names.len() {
        return Err(GenerateError::new(
            InvariantViolation::ResultColumnMismatch,
            plan.origin(),
        ));
    }
    Ok(columns
        .iter()
        .zip(names)
        .map(|(column, name)| {
            if column.name.as_str() == name.name {
                quote(&name.name)
            } else {
                format!("{} AS {}", quote(column.name.as_str()), quote(&name.name))
            }
        })
        .collect())
}
