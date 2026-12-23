//! The JSON result of an `executeJson` case (CS-4.4, "Expected JSON result"): the plan's rows
//! written in the JSON result binding as EXE-3.5 states, then compared with the expected JSON
//! result, columns by position on `name` and `expression`, rows as multisets matched member by
//! member by name.

use duckdb::types::Value as EngineValue;
use menura_contracts::types::common::LogicalType;
use menura_contracts::types::compiled_plan::ResultColumn;
use serde_json::{Map, Number, Value};

use crate::cells::{Cell, actual_cell, describe_exact, exact_of_text};
use crate::ossie::expected_json::{JsonColumn, JsonResult};
use crate::ossie::ost_text::rounded_float;

/// The rows `rows` of a plan with `schema`, written in the JSON result binding (EXE-3.5): one
/// column per `result_schema` column with its `name` and `expression`, and one object per row
/// from each column's `name` to its value: a JSON number for a number, a JSON boolean, a JSON
/// string for text and for every other type, as `ost` writes it, and `null` for NULL.
///
/// # Errors
///
/// Returns why a row cannot be written: it has not one value per column, or a value is out of
/// the range the runner reads.
pub(crate) fn written_result(
    schema: &[ResultColumn],
    rows: &[Vec<EngineValue>],
) -> Result<JsonResult, String> {
    let columns = schema
        .iter()
        .map(|column| JsonColumn {
            name: column.name.clone(),
            expression: column.expression.clone(),
        })
        .collect();
    let rows = rows
        .iter()
        .map(|row| {
            if row.len() != schema.len() {
                return Err(format!(
                    "a row has {} columns, but the result schema has {}",
                    row.len(),
                    schema.len()
                ));
            }
            row.iter()
                .zip(schema)
                .map(|(value, column)| Ok((column.name.clone(), written_value(value, column)?)))
                .collect::<Result<Map<_, _>, String>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(JsonResult { columns, rows })
}

/// The JSON value of `value`, of the column `column` (EXE-3.5).
fn written_value(value: &EngineValue, column: &ResultColumn) -> Result<Value, String> {
    if let EngineValue::Boolean(boolean) = value {
        return Ok(Value::Bool(*boolean));
    }
    Ok(match actual_cell(value, &column.logical_type)? {
        Cell::Null => Value::Null,
        Cell::Exact { mantissa, scale } => {
            let text = describe_exact(mantissa, scale);
            serde_json::from_str::<Number>(&text).map_or(Value::String(text), Value::Number)
        }
        Cell::Float(float) => {
            Number::from_f64(float).map_or_else(|| Value::String(float.to_string()), Value::Number)
        }
        Cell::Text(text) => Value::String(text),
    })
}

/// Why `actual`, the JSON result of a plan with `schema`, differs from `expected`, or `None`
/// when it matches (CS-4.4, "Expected JSON result").
pub(crate) fn json_result_mismatch(
    schema: &[ResultColumn],
    actual: &JsonResult,
    expected: &JsonResult,
) -> Option<String> {
    if actual.columns != expected.columns {
        return Some(format!(
            "the JSON columns are {}, expected {}",
            describe_columns(&actual.columns),
            describe_columns(&expected.columns)
        ));
    }
    let actual_rows: Vec<Vec<(String, Cell)>> = actual
        .rows
        .iter()
        .map(|row| comparable_row(row, |name| float_column(schema, name)))
        .collect();
    let expected_rows: Vec<Vec<(String, Cell)>> = expected
        .rows
        .iter()
        .map(|row| comparable_row(row, |_| false))
        .collect();
    let mut unused: Vec<&Vec<(String, Cell)>> = actual_rows.iter().collect();
    let matched = actual_rows.len() == expected_rows.len()
        && expected_rows.iter().all(|wanted| {
            let found = unused.iter().position(|row| *row == wanted);
            found.map(|index| unused.swap_remove(index)).is_some()
        });
    (!matched).then(|| {
        format!(
            "the JSON rows are {}, expected {}",
            Value::Array(actual.rows.iter().cloned().map(Value::Object).collect()),
            Value::Array(expected.rows.iter().cloned().map(Value::Object).collect())
        )
    })
}

/// Whether the column named `name` holds an approximate number, compared rounded.
fn float_column(schema: &[ResultColumn], name: &str) -> bool {
    schema
        .iter()
        .find(|column| column.name == name)
        .is_some_and(|column| matches!(column.logical_type, LogicalType::Float { .. }))
}

/// The members of `row`, sorted by name, each value as the cell it is compared as; a number of
/// an approximate column, as `rounded` says, is rounded to 2 decimal places.
fn comparable_row(row: &Map<String, Value>, rounded: impl Fn(&str) -> bool) -> Vec<(String, Cell)> {
    let mut members: Vec<(String, Cell)> = row
        .iter()
        .map(|(name, value)| (name.clone(), comparable_value(value, rounded(name))))
        .collect();
    members.sort_by(|left, right| left.0.cmp(&right.0));
    members
}

/// The cell a JSON value is compared as: `null` NULL, a number the number, and any other value
/// its text.
fn comparable_value(value: &Value, rounded: bool) -> Cell {
    match value {
        Value::Null => Cell::Null,
        Value::Number(number) => match (rounded, number.as_f64()) {
            (true, Some(float)) => rounded_float(float),
            _ => {
                exact_of_text(&number.to_string()).unwrap_or_else(|| Cell::Text(number.to_string()))
            }
        },
        Value::String(text) => Cell::Text(text.clone()),
        other => Cell::Text(other.to_string()),
    }
}

fn describe_columns(columns: &[JsonColumn]) -> String {
    let described: Vec<String> = columns
        .iter()
        .map(|column| match &column.expression {
            Some(expression) => format!("{} ({expression})", column.name),
            None => column.name.clone(),
        })
        .collect();
    format!("[{}]", described.join(", "))
}

#[cfg(test)]
mod tests;
