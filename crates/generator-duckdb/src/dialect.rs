//! [`DuckDb`], the `DuckDB` dialect (E6-5): its type names, casts, placeholders and constants.
//! Its statement pieces, calendar and expressions are in their own files; it keeps the default
//! checks, since `DuckDB` expresses every input of the generator.

use menura_contracts::types::common::LogicalType;
use menura_generator::{DialectChecks, DialectTypes, DialectValues};
use menura_model::expression::Literal;
use menura_model::internal_model::OpenEnd;
use serde_json::Value;

use crate::types::physical_type;
use crate::values::{literal_sql, open_end_text, text_sql};

/// The `DuckDB` dialect of the generator (E6-5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DuckDb;

impl DialectTypes for DuckDb {
    fn type_name(&self, logical_type: &LogicalType) -> Option<String> {
        physical_type(logical_type)
    }

    fn column_type_name(&self, logical_type: &LogicalType, _nullable: bool) -> Option<String> {
        physical_type(logical_type)
    }

    fn nullable_type_name(&self, logical_type: &LogicalType) -> Option<String> {
        physical_type(logical_type)
    }

    fn cast(&self, value: &str, logical_type: &LogicalType) -> Option<String> {
        physical_type(logical_type).map(|physical| format!("CAST({value} AS {physical})"))
    }

    fn parameter_type(&self, logical_type: &LogicalType, _value: &Value) -> Option<String> {
        physical_type(logical_type)
    }

    fn text_type(&self) -> String {
        "VARCHAR".to_owned()
    }

    fn date_type(&self) -> String {
        "DATE".to_owned()
    }

    /// `CAST($n AS type)`: the placeholder cast to the `DuckDB` name of its logical type at
    /// every use, so that `DuckDB` never chooses its type among the overloads of the function
    /// or operator that reads it (E6-4.10, E6-4.2).
    fn placeholder(&self, position: u64, type_name: &str) -> String {
        format!("CAST(${position} AS {type_name})")
    }

    fn is_inexpressible(&self, _logical_type: &LogicalType) -> bool {
        false
    }
}

impl DialectValues for DuckDb {
    fn literal(&self, literal: &Literal) -> Option<String> {
        Some(literal_sql(literal))
    }

    fn text_literal(&self, text: &str) -> String {
        text_sql(text)
    }

    fn open_end_constant(&self, open_end: &OpenEnd, logical_type: &LogicalType) -> Option<String> {
        physical_type(logical_type)
            .map(|physical| format!("CAST({} AS {physical})", open_end_text(open_end)))
    }

    fn null_if(&self, value: &str, constant: &str) -> String {
        format!("NULLIF({value}, {constant})")
    }

    fn zero_if_null(&self, value: &str) -> String {
        format!("COALESCE({value}, 0)")
    }
}

impl DialectChecks for DuckDb {}
