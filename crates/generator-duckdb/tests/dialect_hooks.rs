//! The type hooks of the dialect (E6-3.2): the name of a logical type, the types the dialect
//! cannot express (E6-7.12), and its own message for an error.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::LogicalType;
use menura_generator_duckdb::{Dialect, DuckDb, GenerateError};
use support::from_query;

#[test]
fn e6_3_2_the_dialect_names_its_types_and_the_types_it_cannot_express() {
    let dialect: &dyn Dialect = &DuckDb;
    assert_eq!(
        dialect.type_name(&LogicalType::Text).as_deref(),
        Some("VARCHAR")
    );
    assert!(!dialect.is_inexpressible(&LogicalType::Date));
    assert!(!dialect.is_inexpressible(&LogicalType::Time));
    let error = GenerateError::InexpressibleType {
        origin: from_query("/query"),
        subject: None,
    };
    assert!(dialect.error_message(&error).is_none());
}
