//! Constants of model expressions are written inline with their E0.f type, never as parameters
//! (E6-4.11): the values of the model are part of its SQL.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::{FloatBits, LogicalType, TimestampPrecision};
use support::{
    assert_golden, column, decimal, from_model, generate, named, project, reference_time_query,
    scan,
};

#[cfg(test)]
fn double() -> LogicalType {
    LogicalType::Float {
        bits: FloatBits::SixtyFour,
    }
}

#[cfg(test)]
fn wall_clock() -> LogicalType {
    LogicalType::Timestamp {
        precision: TimestampPrecision::Us,
        with_time_zone: false,
    }
}

#[test]
fn e6_4_11_model_constants_are_written_inline() {
    let columns = [
        ("HUGE", "123456789012345678901234567890", decimal(30, 0)),
        ("SMALL", "42", decimal(2, 0)),
        ("PRICE", "12.50", decimal(4, 2)),
        ("HALF", ".5", decimal(2, 1)),
        ("THOUSANDS", "1.5E3", double()),
        ("A_DATE", "DATE '2026-02-03'", LogicalType::Date),
        ("A_TIME", "TIME '10:30:00'", LogicalType::Time),
        (
            "A_TIMESTAMP",
            "TIMESTAMP '2026-02-03 04:05:06'",
            wall_clock(),
        ),
        ("YES", "TRUE", LogicalType::Boolean),
        ("NO", "FALSE", LogicalType::Boolean),
        ("NOTHING", "NULL", LogicalType::Text),
        ("QUOTED", "'it''s'", LogicalType::Text),
    ];
    let plan = project(
        scan("ORDERS", &["REGION"]),
        columns
            .iter()
            .map(|(name, expression, _)| named(name, expression))
            .collect(),
        columns
            .iter()
            .map(|(name, _, logical_type)| column(name, logical_type.clone(), true))
            .collect(),
        from_model("/semantic_model/0/datasets/0/fields/0"),
    );
    let names: Vec<&str> = columns.iter().map(|(name, _, _)| *name).collect();
    let sql = generate(&plan, &reference_time_query(&names))
        .expect("SQL")
        .sql;
    assert_golden(&sql, include_str!("golden/e6_4_11_model_constants.sql"));
}
