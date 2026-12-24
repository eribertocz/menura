//! Golden SQL of the aggregates of E0F-10.5 in one `Aggregate` per region: every simple,
//! distinct and percentile aggregate, and a `FILTER` (E6-4.11).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::{FloatBits, LogicalType};
use support::{
    aggregate, assert_golden, big_integer, column, component, decimal, generate_all, named, scan,
};

#[cfg(test)]
fn double() -> LogicalType {
    LogicalType::Float {
        bits: FloatBits::SixtyFour,
    }
}

/// The aggregate components of the golden file: name, call, filter, result type.
#[cfg(test)]
fn components() -> Vec<(
    &'static str,
    &'static str,
    Option<&'static str>,
    LogicalType,
)> {
    vec![
        (
            "ROWS_OVER_ONE",
            "COUNT(*)",
            Some("QUANTITY > 1"),
            big_integer(),
        ),
        ("VALUES_COUNTED", "COUNT(QUANTITY)", None, big_integer()),
        ("REGIONS", "COUNT(DISTINCT REGION)", None, big_integer()),
        (
            "DISTINCT_TOTAL",
            "SUM(DISTINCT QUANTITY)",
            None,
            big_integer(),
        ),
        ("MEAN", "AVG(AMOUNT)", Some("REGION <> 'x'"), double()),
        ("LOWEST", "MIN(AMOUNT)", None, decimal(10, 2)),
        ("LATEST", "MAX(ORDERED_ON)", None, LogicalType::Date),
        ("SPREAD", "STDDEV(QUANTITY)", None, double()),
        ("SPREAD_POPULATION", "STDDEV_POP(QUANTITY)", None, double()),
        ("SPREAD_SAMPLE", "STDDEV_SAMP(QUANTITY)", None, double()),
        ("VARIANCE_OF", "VARIANCE(QUANTITY)", None, double()),
        ("VARIANCE_POPULATION", "VAR_POP(QUANTITY)", None, double()),
        ("VARIANCE_SAMPLE", "VAR_SAMP(QUANTITY)", None, double()),
        ("MIDDLE", "MEDIAN(AMOUNT)", None, double()),
        (
            "QUARTILE",
            "PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY AMOUNT DESC)",
            None,
            double(),
        ),
        (
            "TOP",
            "PERCENTILE_DISC(1) WITHIN GROUP (ORDER BY QUANTITY)",
            None,
            double(),
        ),
    ]
}

#[test]
fn e0f_10_5_aggregates() {
    let components = components();
    let mut schema = vec![column("REGION", LogicalType::Text, true)];
    schema.extend(
        components
            .iter()
            .map(|(name, _, _, logical_type)| column(name, logical_type.clone(), true)),
    );
    let plan = aggregate(
        scan("ORDERS", &["AMOUNT", "ORDERED_ON", "QUANTITY", "REGION"]),
        vec![named("REGION", "REGION")],
        components
            .iter()
            .map(|(name, call, filter, _)| component(name, call, *filter))
            .collect(),
        schema,
    );
    assert_golden(
        &generate_all(&plan).sql,
        include_str!("golden/e0f_10_5_aggregates.sql"),
    );
}
