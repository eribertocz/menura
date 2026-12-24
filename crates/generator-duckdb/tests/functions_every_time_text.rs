//! Golden SQL of the date, time and text functions (E0F-10.1, E0F-10.2) on `DuckDB`, one file per
//! family, as the query nodes write them: every query value a bound parameter (E6-4.2), every
//! result cast to its type.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::LogicalType;
use support::{BIG_INTEGER, INSTANT, WALL_CLOCK, assert_golden, golden_sql};

/// The columns of [`e0f_10_1_date_and_time_functions`]: name, expression, type.
const E0F_10_1_DATE_AND_TIME_FUNCTIONS_COLUMNS: &[(&str, &str, LogicalType)] = &[
    ("YEAR_OF", "YEAR(ORDERED_ON)", BIG_INTEGER),
    ("QUARTER_OF", "QUARTER(ORDERED_ON)", BIG_INTEGER),
    ("MONTH_OF", "MONTH(CREATED_AT)", BIG_INTEGER),
    ("DAY_OF", "DAY(ORDERED_ON)", BIG_INTEGER),
    ("DAY_OF_YEAR", "DAYOFYEAR(ORDERED_ON)", BIG_INTEGER),
    ("HOUR_OF", "HOUR(CREATED_AT)", BIG_INTEGER),
    ("MINUTE_OF", "MINUTE(CREATED_AT)", BIG_INTEGER),
    ("SECOND_OF", "SECOND(CREATED_AT)", BIG_INTEGER),
    ("WEEK_OF", "EXTRACT(WEEK FROM CREATED_AT)", BIG_INTEGER),
    ("YEAR_PART", "EXTRACT(YEAR FROM ORDERED_ON)", BIG_INTEGER),
    (
        "QUARTER_PART",
        "EXTRACT(QUARTER FROM ORDERED_ON)",
        BIG_INTEGER,
    ),
    ("MONTH_PART", "EXTRACT(MONTH FROM ORDERED_ON)", BIG_INTEGER),
    ("DAY_PART", "EXTRACT(DAY FROM ORDERED_ON)", BIG_INTEGER),
    (
        "DAY_OF_YEAR_PART",
        "EXTRACT(DAYOFYEAR FROM ORDERED_ON)",
        BIG_INTEGER,
    ),
    ("HOUR_PART", "EXTRACT(HOUR FROM CREATED_AT)", BIG_INTEGER),
    (
        "MINUTE_PART",
        "EXTRACT(MINUTE FROM CREATED_AT)",
        BIG_INTEGER,
    ),
    (
        "SECOND_PART",
        "EXTRACT(SECOND FROM CREATED_AT)",
        BIG_INTEGER,
    ),
    (
        "YEAR_START",
        "DATE_TRUNC('year', ORDERED_ON)",
        LogicalType::Date,
    ),
    (
        "QUARTER_START",
        "DATE_TRUNC('quarter', ORDERED_ON)",
        LogicalType::Date,
    ),
    (
        "WEEK_START",
        "DATE_TRUNC('week', ORDERED_ON)",
        LogicalType::Date,
    ),
    ("DAY_START", "DATE_TRUNC('day', CREATED_AT)", INSTANT),
    ("MINUTE_START", "DATE_TRUNC('minute', CREATED_AT)", INSTANT),
    ("SECOND_START", "DATE_TRUNC('second', CREATED_AT)", INSTANT),
    (
        "NEXT_YEAR",
        "DATEADD(year, 1, ORDERED_ON)",
        LogicalType::Date,
    ),
    (
        "NEXT_QUARTER",
        "DATEADD(quarter, 1, ORDERED_ON)",
        LogicalType::Date,
    ),
    (
        "NEXT_WEEK",
        "DATEADD(week, 1, ORDERED_ON)",
        LogicalType::Date,
    ),
    (
        "NEXT_DAY",
        "DATEADD(day, QUANTITY, ORDERED_ON)",
        LogicalType::Date,
    ),
    ("NEXT_HOUR", "DATEADD(hour, 1, CREATED_AT)", INSTANT),
    ("NEXT_SECOND", "DATEADD(second, 30, CREATED_AT)", INSTANT),
    (
        "QUARTERS",
        "DATEDIFF(quarter, ORDERED_ON, CURRENT_DATE)",
        BIG_INTEGER,
    ),
    (
        "MONTHS",
        "DATEDIFF(month, ORDERED_ON, CURRENT_DATE)",
        BIG_INTEGER,
    ),
    (
        "DAYS",
        "DATEDIFF(day, ORDERED_ON, CURRENT_DATE)",
        BIG_INTEGER,
    ),
    (
        "HOURS",
        "DATEDIFF(hour, CREATED_AT, CREATED_AT)",
        BIG_INTEGER,
    ),
    (
        "MINUTES",
        "DATEDIFF(minute, CREATED_AT, CREATED_AT)",
        BIG_INTEGER,
    ),
    (
        "SECONDS_BETWEEN",
        "DATEDIFF(second, CREATED_AT, CREATED_AT)",
        BIG_INTEGER,
    ),
    ("DAY_OF_INSTANT", "TO_DATE(REGION)", LogicalType::Date),
    ("INSTANT_OF_DAY", "TO_TIMESTAMP(REGION)", WALL_CLOCK),
    ("NOW", "CURRENT_TIMESTAMP", WALL_CLOCK),
    ("TIME_NOW", "CURRENT_TIME", LogicalType::Time),
    ("WEEKDAY", "EXTRACT(DAYOFWEEK FROM ORDERED_ON)", BIG_INTEGER),
    (
        "MONTH_START",
        "DATE_TRUNC('month', ORDERED_ON)",
        LogicalType::Date,
    ),
    ("HOUR_START", "DATE_TRUNC('hour', CREATED_AT)", INSTANT),
    ("LATER", "DATEADD(month, 1, ORDERED_ON)", LogicalType::Date),
    (
        "LATER_INSTANT",
        "DATEADD(minute, QUANTITY, CREATED_AT)",
        INSTANT,
    ),
    (
        "WEEKS",
        "DATEDIFF(week, ORDERED_ON, CURRENT_DATE)",
        BIG_INTEGER,
    ),
    (
        "YEARS",
        "DATEDIFF(year, ORDERED_ON, CURRENT_DATE)",
        BIG_INTEGER,
    ),
];

/// The columns of [`e0f_10_2_text_functions`]: name, expression, type.
const E0F_10_2_TEXT_FUNCTIONS_COLUMNS: &[(&str, &str, LogicalType)] = &[
    ("JOINED", "CONCAT(REGION, '-', REGION)", LogicalType::Text),
    ("SIZE", "LENGTH(REGION)", BIG_INTEGER),
    ("LOWERED", "LOWER(REGION)", LogicalType::Text),
    ("UPPERED", "UPPER(REGION)", LogicalType::Text),
    ("TRIMMED", "TRIM(REGION)", LogicalType::Text),
    ("LEFT_TRIMMED", "LTRIM(REGION)", LogicalType::Text),
    ("RIGHT_TRIMMED", "RTRIM(REGION)", LogicalType::Text),
    ("HEAD", "LEFT(REGION, QUANTITY)", LogicalType::Text),
    ("TAIL", "RIGHT(REGION, 2)", LogicalType::Text),
    ("PART", "SUBSTRING(REGION, 2, 3)", LogicalType::Text),
    ("REST", "SUBSTRING(REGION, QUANTITY)", LogicalType::Text),
    ("REPLACED", "REPLACE(REGION, 'o', '0')", LogicalType::Text),
    ("SPLIT", "SPLIT_PART(REGION, '-', 2)", LogicalType::Text),
    ("FOUND", "POSITION('o' IN REGION)", BIG_INTEGER),
    ("INDEX", "CHARINDEX('o', REGION)", BIG_INTEGER),
    ("HAS", "CONTAINS(REGION, 'or')", LogicalType::Boolean),
    ("STARTS", "STARTSWITH(REGION, 'n')", LogicalType::Boolean),
    ("ENDS", "ENDSWITH(REGION, 'h')", LogicalType::Boolean),
    (
        "PATTERN",
        "REGEXP_LIKE(REGION, '^n.*h$')",
        LogicalType::Boolean,
    ),
    ("MATCHES", "REGION LIKE 'n%'", LogicalType::Boolean),
    (
        "MATCHES_ANY_CASE",
        "REGION ILIKE 'N%'",
        LogicalType::Boolean,
    ),
    ("NOT_MATCHES", "REGION NOT LIKE '%h'", LogicalType::Boolean),
];

#[test]
fn e0f_10_1_date_and_time_functions() {
    assert_golden(
        &golden_sql(E0F_10_1_DATE_AND_TIME_FUNCTIONS_COLUMNS),
        include_str!("golden/e0f_10_1_date_time_every.sql"),
    );
}

#[test]
fn e0f_10_2_text_functions() {
    assert_golden(
        &golden_sql(E0F_10_2_TEXT_FUNCTIONS_COLUMNS),
        include_str!("golden/e0f_10_2_text_every.sql"),
    );
}
