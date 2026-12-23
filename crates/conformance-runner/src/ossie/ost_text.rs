//! What a value is compared as with a cell of an expected table (CS-4.4, "Comparison"): an
//! exact number, an approximate number rounded to 2 decimal places, or the text `ost` writes for
//! it (`ost/docs/ost.md`, "Types").

use duckdb::types::Value;
use menura_contracts::types::common::LogicalType;

use crate::calendar::{format_date, format_time};
use crate::cells::{Cell, actual_cell, describe_exact, exact_cell};

const MICROSECONDS_PER_DAY: i64 = 86_400_000_000;
const NANOSECONDS_PER_SECOND: u128 = 1_000_000_000;
const SECONDS_PER_DAY: u128 = 86_400;

/// The cell that `value`, of a column of type `logical_type`, is compared as: `Null`, `Exact`
/// for an exact or rounded approximate number, or `Text`.
///
/// # Errors
///
/// Returns why the value cannot be compared, such as a type `ost` does not print.
pub(crate) fn comparable_cell(value: &Value, logical_type: &LogicalType) -> Result<Cell, String> {
    if matches!(value, Value::Null) {
        return Ok(Cell::Null);
    }
    match logical_type {
        LogicalType::Integer { .. } | LogicalType::Decimal { .. } | LogicalType::Text => {
            actual_cell(value, logical_type)
        }
        LogicalType::Float { .. } => match actual_cell(value, logical_type)? {
            Cell::Float(float) => Ok(rounded_float(float)),
            Cell::Exact { mantissa, scale } => Ok(rounded(&describe_exact(mantissa, scale))
                .unwrap_or(Cell::Exact { mantissa, scale })),
            other => Ok(other),
        },
        _ => ost_text(value, logical_type).map(Cell::Text),
    }
}

/// A finite float rounded to 2 decimal places, halves away from zero, from its exact binary
/// value; any other float as `ost` writes it.
pub(crate) fn rounded_float(float: f64) -> Cell {
    if !float.is_finite() {
        let text = if float.is_nan() {
            "nan"
        } else if float > 0.0 {
            "inf"
        } else {
            "-inf"
        };
        return Cell::Text(text.to_owned());
    }
    rounded(&format!("{float:.1100}")).unwrap_or_else(|| Cell::Text(format!("{float}")))
}

/// The decimal number `text` (an optional `-`, digits, and an optional fraction) rounded to 2
/// decimal places, halves away from zero, or `None` when it is out of the compared range.
fn rounded(text: &str) -> Option<Cell> {
    let negative = text.starts_with('-');
    let unsigned = text.trim_start_matches('-');
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let fraction = format!("{fraction:0<3}");
    let mut magnitude: i128 = format!("{whole}{}", &fraction[..2]).parse().ok()?;
    if fraction.as_bytes()[2] >= b'5' {
        magnitude = magnitude.checked_add(1)?;
    }
    Some(exact_cell(if negative { -magnitude } else { magnitude }, 2))
}

/// The text `ost` writes for a value, of a column of type `logical_type`, that is not a number.
fn ost_text(value: &Value, logical_type: &LogicalType) -> Result<String, String> {
    match value {
        Value::Boolean(boolean) => Ok(boolean.to_string()),
        Value::Date32(days) => Ok(format_date(i64::from(*days))),
        Value::Time64(unit, time) => Ok(format_time(unit.to_micros(*time))),
        Value::Timestamp(unit, timestamp) => {
            let text = timestamp_text(unit.to_micros(*timestamp));
            let with_time_zone = matches!(
                logical_type,
                LogicalType::Timestamp {
                    with_time_zone: true,
                    ..
                }
            );
            Ok(if with_time_zone {
                format!("{text}+00")
            } else {
                text
            })
        }
        Value::Interval {
            months,
            days,
            nanos,
        } => interval_text(*months, *days, *nanos),
        Value::Text(text) | Value::Enum(text) => Ok(text.clone()),
        other => Err(format!("ost does not print the value {other:?}")),
    }
}

/// A timestamp: a date, a space and a time; one with time zone is in UTC.
fn timestamp_text(micros: i64) -> String {
    let days = micros.div_euclid(MICROSECONDS_PER_DAY);
    let time = micros.rem_euclid(MICROSECONDS_PER_DAY);
    format!("{} {}", format_date(days), format_time(time))
}

/// An interval as an ISO 8601 duration, a day being 24 hours; an interval with months is outside
/// the common core of `ost`.
fn interval_text(months: i32, days: i32, nanos: i64) -> Result<String, String> {
    if months != 0 {
        return Err("ost does not print an interval with months".to_owned());
    }
    let nanoseconds_per_day = i128::try_from(SECONDS_PER_DAY * NANOSECONDS_PER_SECOND)
        .map_err(|_| "the length of a day is out of range".to_owned())?;
    let total = i128::from(days) * nanoseconds_per_day + i128::from(nanos);
    if total == 0 {
        return Ok("PT0S".to_owned());
    }
    let sign = if total < 0 { "-" } else { "" };
    let magnitude = total.unsigned_abs();
    let seconds = magnitude / NANOSECONDS_PER_SECOND;
    let fraction = magnitude % NANOSECONDS_PER_SECOND;
    let (day_count, hours, minutes, whole_seconds) = (
        seconds / SECONDS_PER_DAY,
        seconds / 3_600 % 24,
        seconds / 60 % 60,
        seconds % 60,
    );
    let date_part = if day_count > 0 {
        format!("{day_count}D")
    } else {
        String::new()
    };
    let unit = |amount: u128, letter: char| {
        if amount > 0 {
            format!("{amount}{letter}")
        } else {
            String::new()
        }
    };
    let seconds_part = if whole_seconds > 0 || fraction > 0 {
        seconds_text(whole_seconds, fraction)
    } else {
        String::new()
    };
    let time_part = format!("{}{}{seconds_part}", unit(hours, 'H'), unit(minutes, 'M'));
    let separator = if time_part.is_empty() { "" } else { "T" };
    Ok(format!("{sign}P{date_part}{separator}{time_part}"))
}

fn seconds_text(seconds: u128, fraction: u128) -> String {
    if fraction == 0 {
        return format!("{seconds}S");
    }
    let digits = format!("{fraction:09}");
    format!("{seconds}.{}S", digits.trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::common::{FloatBits, IntegerBits};

    use super::*;

    fn float() -> LogicalType {
        LogicalType::Float {
            bits: FloatBits::SixtyFour,
        }
    }

    #[test]
    fn cs_4_4_an_approximate_numeric_is_rounded_to_2_places_halves_away_from_zero() {
        let cell = |value: f64| comparable_cell(&Value::Double(value), &float()).unwrap();
        assert_eq!(cell(2_073.214_285_714_286), exact_cell(207_321, 2));
        assert_eq!(cell(0.125), exact_cell(13, 2));
        assert_eq!(cell(-0.125), exact_cell(-13, 2));
        assert_eq!(cell(2.675), exact_cell(267, 2));
        assert_eq!(cell(-0.001), exact_cell(0, 0));
        assert_eq!(cell(5.0), exact_cell(5, 0));
    }

    #[test]
    fn cs_4_4_exact_numerics_and_text_are_compared_as_they_are() {
        let integer = LogicalType::Integer {
            bits: IntegerBits::SixtyFour,
            signed: true,
        };
        assert_eq!(
            comparable_cell(&Value::BigInt(29_025), &integer),
            Ok(exact_cell(29_025, 0))
        );
        assert_eq!(
            comparable_cell(&Value::Text(" a".to_owned()), &LogicalType::Text),
            Ok(Cell::Text(" a".to_owned()))
        );
        assert_eq!(comparable_cell(&Value::Null, &float()), Ok(Cell::Null));
    }

    #[test]
    fn cs_4_4_other_values_are_compared_as_the_text_ost_writes() {
        assert_eq!(
            comparable_cell(&Value::Boolean(true), &LogicalType::Boolean),
            Ok(Cell::Text("true".to_owned()))
        );
        assert_eq!(
            comparable_cell(&Value::Date32(19_792), &LogicalType::Date),
            Ok(Cell::Text("2024-03-10".to_owned()))
        );
        assert_eq!(
            interval_text(0, 3, 14_706_500_000_000),
            Ok("P3DT4H5M6.5S".to_owned())
        );
        assert_eq!(
            interval_text(0, 0, -3_600_000_000_000),
            Ok("-PT1H".to_owned())
        );
        assert_eq!(
            interval_text(0, 1, 3_600_000_000_000),
            Ok("P1DT1H".to_owned())
        );
        assert_eq!(interval_text(0, 0, 0), Ok("PT0S".to_owned()));
        assert_eq!(
            timestamp_text(1_710_074_096_500_000),
            "2024-03-10 12:34:56.5"
        );
    }
}
