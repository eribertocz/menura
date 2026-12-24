//! The messages of the errors `ClickHouse` reports (E6-8): `E6-01` for what the dialect cannot
//! express (E6-7.1, E6-7.12, SQJ-8.2) and `E_UNSUPPORTED_QUERY` for two equal output names
//! (E6-7.17).

use menura_generator::GenerateError;

/// The message of `E6-01` (E6-7.12, E6-8).
const INEXPRESSIBLE_TYPE: &str = "needs a value the `clickhouse` dialect cannot express: a \
    `time`, an `interval`, a `timestamp` without time zone, a nullable `list`, or a date outside \
    1900-01-01 to 2299-12-31; use the `duckdb` dialect or change the element";

/// The message of `E6-01` for a relation `source` of three or more parts (E6-7.1, E6-8).
const INEXPRESSIBLE_SOURCE: &str = "reads a relation `source` of three or more parts, which \
    the `clickhouse` dialect cannot express: `ClickHouse` names a table as `table` or \
    `database.table`; use the `duckdb` dialect or change the `source`";

/// The message of `E6-01` for an outer join whose condition `ClickHouse` cannot join on
/// (SQJ-8.2, E6-8).
const INEXPRESSIBLE_JOIN: &str = "has an `ON` condition the `clickhouse` dialect cannot join \
    on: it needs at least one top-level `AND` conjunct `x = y` between a column of the relations \
    before it and a column of the relation it names, and no other conjunct that reads both; use \
    the `duckdb` dialect or change the condition";

/// The message of `E_UNSUPPORTED_QUERY` for two equal output names (E6-7.17).
const EQUAL_OUTPUT_NAMES: &str = "repeats an earlier output name, and the `clickhouse` \
    dialect cannot return two result columns of the same name; give one of them an `alias` or \
    use the `duckdb` dialect";

/// The message of `error`; `None` for an internal error.
pub(crate) fn error_message(error: &GenerateError) -> Option<String> {
    let message = match error {
        GenerateError::InexpressibleType { subject, .. } => match subject {
            Some(subject) => format!("`{subject}` {INEXPRESSIBLE_TYPE}"),
            None => format!("this element {INEXPRESSIBLE_TYPE}"),
        },
        GenerateError::InexpressibleSource { dataset, .. } => {
            format!("`dataset:{dataset}` {INEXPRESSIBLE_SOURCE}")
        }
        GenerateError::InexpressibleJoin { relation, .. } => {
            format!("the outer join of relation `{relation}` {INEXPRESSIBLE_JOIN}")
        }
        GenerateError::EqualOutputNames { name, .. } => {
            format!("the output name `{name}` {EQUAL_OUTPUT_NAMES}")
        }
        GenerateError::Invariant { .. } => return None,
    };
    Some(message)
}
