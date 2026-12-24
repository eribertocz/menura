//! The golden SQL of the E0F-10 function families: one query `Project` of `ORDERS` per family.

use menura_contracts::types::common::{FloatBits, IntegerBits, LogicalType, TimestampPrecision};

use super::{column, from_query, generate, named, project, reference_time_query, scan};

/// The 64-bit signed integer.
pub(crate) const BIG_INTEGER: LogicalType = LogicalType::Integer {
    bits: IntegerBits::SixtyFour,
    signed: true,
};

/// The 64-bit float.
pub(crate) const DOUBLE: LogicalType = LogicalType::Float {
    bits: FloatBits::SixtyFour,
};

/// `timestamp with time zone`, precision `us`.
pub(crate) const INSTANT: LogicalType = LogicalType::Timestamp {
    precision: TimestampPrecision::Us,
    with_time_zone: true,
};

/// `timestamp` without time zone, precision `us`.
pub(crate) const WALL_CLOCK: LogicalType = LogicalType::Timestamp {
    precision: TimestampPrecision::Us,
    with_time_zone: false,
};

/// The fields of `ORDERS` the function goldens read.
pub(crate) const FIELDS: &[&str] = &["AMOUNT", "CREATED_AT", "ORDERED_ON", "QUANTITY", "REGION"];

/// The SQL of a query `Project` of `ORDERS` computing `columns`: name, expression, type.
pub(crate) fn golden_sql(columns: &[(&str, &str, LogicalType)]) -> String {
    let plan = project(
        scan("ORDERS", FIELDS),
        columns
            .iter()
            .map(|(name, expression, _)| named(name, expression))
            .collect(),
        columns
            .iter()
            .map(|(name, _, logical_type)| column(name, logical_type.clone(), true))
            .collect(),
        from_query("/query"),
    );
    let names: Vec<&str> = columns.iter().map(|(name, _, _)| *name).collect();
    generate(&plan, &reference_time_query(&names))
        .expect("SQL")
        .sql
}
