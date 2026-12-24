//! Golden SQL of the numeric and conditional functions (E0F-10.3, E0F-10.4) on `DuckDB`, one file
//! per family, as the query nodes write them: every query value a bound parameter (E6-4.2), every
//! result cast to its type.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::LogicalType;
use support::{BIG_INTEGER, DOUBLE, WALL_CLOCK, assert_golden, golden_sql};

/// The columns of [`e0f_10_3_numeric_functions`]: name, expression, type.
const E0F_10_3_NUMERIC_FUNCTIONS_COLUMNS: &[(&str, &str, LogicalType)] = &[
    ("ABSOLUTE", "ABS(QUANTITY)", BIG_INTEGER),
    (
        "ABSOLUTE_AMOUNT",
        "ABS(AMOUNT)",
        LogicalType::Decimal {
            precision: 10,
            scale: 2,
        },
    ),
    ("SIGNED", "SIGN(AMOUNT)", BIG_INTEGER),
    (
        "FLOORED",
        "FLOOR(AMOUNT)",
        LogicalType::Decimal {
            precision: 10,
            scale: 0,
        },
    ),
    (
        "CEILED",
        "CEIL(AMOUNT)",
        LogicalType::Decimal {
            precision: 10,
            scale: 0,
        },
    ),
    (
        "ROUNDED",
        "ROUND(AMOUNT, 1)",
        LogicalType::Decimal {
            precision: 10,
            scale: 1,
        },
    ),
    ("ROUNDED_TENS", "ROUND(QUANTITY, -1)", BIG_INTEGER),
    ("ROUNDED_FLOAT", "ROUND(SQRT(QUANTITY))", DOUBLE),
    (
        "TRUNCATED",
        "TRUNC(AMOUNT, 1)",
        LogicalType::Decimal {
            precision: 10,
            scale: 1,
        },
    ),
    ("TRUNCATED_INTEGER", "TRUNCATE(QUANTITY)", BIG_INTEGER),
    ("REMAINDER", "MOD(QUANTITY, 3)", BIG_INTEGER),
    (
        "REMAINDER_AMOUNT",
        "MOD(AMOUNT, QUANTITY)",
        LogicalType::Decimal {
            precision: 10,
            scale: 2,
        },
    ),
    ("SQUARED", "POWER(QUANTITY, 2)", DOUBLE),
    ("ROOT", "SQRT(QUANTITY)", DOUBLE),
    ("GROWN", "EXP(QUANTITY)", DOUBLE),
    ("NATURAL", "LN(QUANTITY)", DOUBLE),
    ("BASE_TWO", "LOG(2, QUANTITY)", DOUBLE),
    ("DECIMAL_LOG", "LOG10(QUANTITY)", DOUBLE),
    ("LARGEST", "GREATEST(QUANTITY, 3, 7)", BIG_INTEGER),
    (
        "SMALLEST",
        "LEAST(AMOUNT, 2.5)",
        LogicalType::Decimal {
            precision: 10,
            scale: 2,
        },
    ),
    ("DIVIDED", "AMOUNT / QUANTITY", DOUBLE),
    ("NEGATED", "-QUANTITY + 1", BIG_INTEGER),
    (
        "SCALED",
        "AMOUNT * 2 - QUANTITY",
        LogicalType::Decimal {
            precision: 10,
            scale: 2,
        },
    ),
    ("PLUS", "+QUANTITY", BIG_INTEGER),
    ("ABSOLUTE_FLOAT", "ABS(SQRT(QUANTITY))", DOUBLE),
    ("FLOORED_FLOAT", "FLOOR(SQRT(QUANTITY))", DOUBLE),
    ("ROUNDED_HUGE", "ROUND(QUANTITY, -40)", BIG_INTEGER),
    ("TRUNCATED_FLOAT", "TRUNC(SQRT(QUANTITY))", DOUBLE),
    ("TRUNCATED_FLOAT_DIGITS", "TRUNC(SQRT(QUANTITY), 2)", DOUBLE),
    ("TRUNCATED_FLOAT_TENS", "TRUNC(SQRT(QUANTITY), -1)", DOUBLE),
    ("ROUNDED_FLOAT_DIGITS", "ROUND(SQRT(QUANTITY), 2)", DOUBLE),
    ("AT_MOST", "QUANTITY <= 3", LogicalType::Boolean),
    ("AT_LEAST", "QUANTITY >= 3", LogicalType::Boolean),
];

/// The columns of [`e0f_10_4_conditional_functions`]: name, expression, type.
const E0F_10_4_CONDITIONAL_FUNCTIONS_COLUMNS: &[(&str, &str, LogicalType)] = &[
    (
        "CHOSEN",
        "IF(QUANTITY > 2, REGION, 'few')",
        LogicalType::Text,
    ),
    (
        "CHOSEN_TOO",
        "IFF(AMOUNT IS NULL, 0, QUANTITY)",
        BIG_INTEGER,
    ),
    ("UNLESS", "NULLIF(QUANTITY, 0)", BIG_INTEGER),
    (
        "FIRST",
        "COALESCE(REGION, 'none', 'other')",
        LogicalType::Text,
    ),
    ("DEFAULTED", "IFNULL(QUANTITY, 0)", BIG_INTEGER),
    ("DEFAULTED_TOO", "NVL(REGION, '')", LogicalType::Text),
    ("EITHER", "NVL2(REGION, 1, 0)", BIG_INTEGER),
    (
        "ZERO",
        "ZEROIFNULL(AMOUNT)",
        LogicalType::Decimal {
            precision: 10,
            scale: 2,
        },
    ),
    ("NOT_ZERO", "NULLIFZERO(QUANTITY)", BIG_INTEGER),
    (
        "BUCKET",
        "CASE WHEN QUANTITY < 2 THEN 'small' WHEN QUANTITY < 5 THEN 'medium' ELSE 'large' END",
        LogicalType::Text,
    ),
    (
        "NAMED",
        "CASE REGION WHEN 'north' THEN 1 WHEN 'south' THEN 2 END",
        BIG_INTEGER,
    ),
    (
        "BETWEEN_BOUNDS",
        "QUANTITY BETWEEN 2 AND 5",
        LogicalType::Boolean,
    ),
    (
        "LISTED",
        "REGION IN ('north', 'south')",
        LogicalType::Boolean,
    ),
    ("NOT_LISTED", "QUANTITY NOT IN (1, 2)", LogicalType::Boolean),
    (
        "DISTINCT_FROM",
        "REGION IS DISTINCT FROM 'north'",
        LogicalType::Boolean,
    ),
    (
        "BOTH",
        "QUANTITY > 1 AND NOT (AMOUNT < 2 OR REGION = 'x')",
        LogicalType::Boolean,
    ),
    ("TYPED", "CAST(QUANTITY AS VARCHAR)", LogicalType::Text),
    ("AS_INTEGER", "CAST(AMOUNT AS INTEGER)", BIG_INTEGER),
    ("AS_BIG_INTEGER", "CAST(AMOUNT AS BIGINT)", BIG_INTEGER),
    (
        "AS_DECIMAL",
        "CAST(QUANTITY AS DECIMAL(12, 3))",
        LogicalType::Decimal {
            precision: 12,
            scale: 3,
        },
    ),
    ("AS_DOUBLE", "CAST(QUANTITY AS DOUBLE)", DOUBLE),
    (
        "AS_BOOLEAN",
        "CAST(QUANTITY AS BOOLEAN)",
        LogicalType::Boolean,
    ),
    ("AS_DATE", "CAST(REGION AS DATE)", LogicalType::Date),
    (
        "NOT_DISTINCT_FROM",
        "REGION IS NOT DISTINCT FROM 'north'",
        LogicalType::Boolean,
    ),
    ("AS_TIME", "CAST(REGION AS TIME)", LogicalType::Time),
    ("AS_TIMESTAMP", "CAST(REGION AS TIMESTAMP)", WALL_CLOCK),
];

#[test]
fn e0f_10_3_numeric_functions() {
    assert_golden(
        &golden_sql(E0F_10_3_NUMERIC_FUNCTIONS_COLUMNS),
        include_str!("golden/e0f_10_3_numbers_every.sql"),
    );
}

#[test]
fn e0f_10_4_conditional_functions() {
    assert_golden(
        &golden_sql(E0F_10_4_CONDITIONAL_FUNCTIONS_COLUMNS),
        include_str!("golden/e0f_10_4_conditionals_every.sql"),
    );
}
