//! The result schema (PLN-1): the columns of the final node, with their roles from the query
//! and their names under its result binding (QRY-8), and the items of the outermost `SELECT`,
//! which name each result column by its result name (E6-4.16).

use menura_contracts::types::compiled_plan::{ColumnRole, ResultColumn};
use menura_representations::bound_query::BoundQuery;
use menura_representations::columns::OutputColumn;
use menura_representations::logical_plan::PlanNode;

use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;

/// The output columns of `plan`, the final node, whose columns are the outputs in output order:
/// each name and `expression` is the result name at the same position (QRY-8.1, QRY-8.3), each
/// role that of the query column at the same position, and the rank outputs that follow them
/// have `role: rank` (RNK-6.7), and each `physical_type` the name of its type in `dialect`
/// (E6-5.6, E6-7.2).
pub(crate) fn result_schema(
    dialect: &dyn Dialect,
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
    if columns.len() != roles.len() {
        return Err(error(InvariantViolation::ResultColumnMismatch));
    }
    columns
        .iter()
        .zip(roles)
        .zip(names)
        .map(|((column, role), name)| {
            let physical_type = dialect
                .column_type_name(&column.logical_type, column.nullable)
                .ok_or_else(|| error(InvariantViolation::UnsupportedType))?;
            let mut result_column = ResultColumn::new(
                name.name,
                role,
                column.logical_type.clone(),
                physical_type,
                column.nullable,
            );
            result_column.expression = name.expression;
            Ok(result_column)
        })
        .collect()
}

/// The items of the outermost `SELECT` over `plan`, the final node, whose columns
/// [`result_schema`] matched with the result names of `query`: each column named by its result
/// name (E6-4.16), renamed only when its name in the plan differs, so that equal result names
/// never make a reference of the statement ambiguous (QRY-8.1).
pub(crate) fn output_items(plan: &PlanNode, query: &BoundQuery) -> Vec<String> {
    plan.schema()
        .columns()
        .iter()
        .zip(query.result_names())
        .map(|(column, name)| {
            if column.name.as_str() == name.name {
                quote(&name.name)
            } else {
                format!("{} AS {}", quote(column.name.as_str()), quote(&name.name))
            }
        })
        .collect()
}
