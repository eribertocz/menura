//! The values CS-2.4 compares: a value the plan returns or a field of the `rows` file, reduced
//! by the logical type of its column to NULL, an exact number, a float or its CON-4 text.

use std::cmp::Ordering;

use duckdb::types::Value;
use menura_contracts::types::common::LogicalType;

use crate::calendar::{format_date, format_time, format_timestamp};
use crate::csv_rows::CsvField;

/// A value reduced to what CS-2.4 compares.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cell {
    Null,
    /// An integer or a decimal: the digits without trailing fraction zeros, and the scale left.
    Exact {
        mantissa: i128,
        scale: u32,
    },
    Float(f64),
    Text(String),
}

/// The cell of a value the plan returned in a column of type `logical_type`.
pub(crate) fn actual_cell(value: &Value, logical_type: &LogicalType) -> Result<Cell, String> {
    let exact = |mantissa: i128| Ok(exact_cell(mantissa, 0));
    match value {
        Value::Null => Ok(Cell::Null),
        Value::Boolean(boolean) => Ok(Cell::Text(boolean.to_string())),
        Value::TinyInt(integer) => exact(i128::from(*integer)),
        Value::SmallInt(integer) => exact(i128::from(*integer)),
        Value::Int(integer) => exact(i128::from(*integer)),
        Value::BigInt(integer) => exact(i128::from(*integer)),
        Value::HugeInt(integer) => exact(*integer),
        Value::UTinyInt(integer) => exact(i128::from(*integer)),
        Value::USmallInt(integer) => exact(i128::from(*integer)),
        Value::UInt(integer) => exact(i128::from(*integer)),
        Value::UBigInt(integer) => exact(i128::from(*integer)),
        Value::UHugeInt(integer) => i128::try_from(*integer)
            .map_err(|_| format!("the value {integer} is out of the compared range"))
            .and_then(exact),
        Value::Decimal(decimal) => Ok(exact_cell(decimal.value(), u32::from(decimal.scale()))),
        Value::Float(float) => Ok(Cell::Float(f64::from(*float))),
        Value::Double(float) => Ok(Cell::Float(*float)),
        Value::Text(text) | Value::Enum(text) => Ok(Cell::Text(text.clone())),
        Value::Date32(days) => Ok(Cell::Text(format_date(i64::from(*days)))),
        Value::Time64(unit, time) => Ok(Cell::Text(format_time(unit.to_micros(*time)))),
        Value::Timestamp(unit, timestamp) => {
            let with_time_zone = matches!(
                logical_type,
                LogicalType::Timestamp {
                    with_time_zone: true,
                    ..
                }
            );
            Ok(Cell::Text(format_timestamp(
                unit.to_micros(*timestamp),
                with_time_zone,
            )))
        }
        other => Err(format!("the runner cannot compare the value {other:?}")),
    }
}

/// The cell of an expected field of a `rows` file in a column of type `logical_type`: an
/// unquoted field as [`unquoted_cell`] reads it; a quoted one the same way, except that a float
/// must be written as a decimal number (CS-2.4a).
pub(crate) fn expected_cell(field: &CsvField, logical_type: &LogicalType) -> Result<Cell, String> {
    match field {
        CsvField::Null => Ok(Cell::Null),
        CsvField::Unquoted(text) => unquoted_cell(text, logical_type),
        CsvField::Quoted(text) => match logical_type {
            LogicalType::Float { .. } => finite_float_of_text(text)
                .map(Cell::Float)
                .ok_or_else(|| format!("`\"{text}\"` is not a float")),
            _ => unquoted_cell(text, logical_type),
        },
    }
}

/// The cell of the unquoted, non-NULL text `text` in a column of type `logical_type`: an exact
/// number, a float written as a decimal number or as `NaN`, `Infinity` or `-Infinity`
/// (CS-2.4a), or any other value as its text.
pub(crate) fn unquoted_cell(text: &str, logical_type: &LogicalType) -> Result<Cell, String> {
    match logical_type {
        LogicalType::Integer { .. } | LogicalType::Decimal { .. } => {
            exact_of_text(text).ok_or_else(|| format!("`{text}` is not an exact number"))
        }
        LogicalType::Float { .. } => float_of_text(text)
            .map(Cell::Float)
            .ok_or_else(|| format!("`{text}` is not a float")),
        _ => Ok(Cell::Text(text.to_owned())),
    }
}

/// A float written as a decimal number, or as `NaN`, `Infinity` or `-Infinity` (CS-2.4a). Any
/// other spelling of a value that is not finite, such as `nan` or `inf`, is not a float.
fn float_of_text(text: &str) -> Option<f64> {
    match text {
        "NaN" => Some(f64::NAN),
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => finite_float_of_text(text),
    }
}

/// A finite float written as a decimal number.
fn finite_float_of_text(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|float| float.is_finite())
}

/// Whether two floats are equal under CS-2.4a: a NaN equals a NaN and no other value, an
/// infinity equals only the same infinity, and two finite floats are equal within the relative
/// `tolerance` when there is one, exactly otherwise.
pub(crate) fn floats_equal(actual: f64, expected: f64, tolerance: Option<f64>) -> bool {
    if actual.is_nan() || expected.is_nan() {
        return actual.is_nan() && expected.is_nan();
    }
    match tolerance {
        Some(tolerance) if actual.is_finite() && expected.is_finite() => {
            (actual - expected).abs() <= tolerance * actual.abs().max(expected.abs())
        }
        _ => actual.partial_cmp(&expected) == Some(Ordering::Equal),
    }
}

/// An exact number written with an optional `-`, digits and an optional fraction.
pub(crate) fn exact_of_text(text: &str) -> Option<Cell> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let all_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }
    let magnitude: i128 = format!("{whole}{fraction}").parse().ok()?;
    let mantissa = if text.starts_with('-') {
        -magnitude
    } else {
        magnitude
    };
    Some(exact_cell(mantissa, u32::try_from(fraction.len()).ok()?))
}

/// An exact number without trailing fraction zeros, so that `45` and `45.00` are equal.
pub(crate) fn exact_cell(mut mantissa: i128, mut scale: u32) -> Cell {
    while scale > 0 && mantissa % 10 == 0 {
        mantissa /= 10;
        scale -= 1;
    }
    Cell::Exact { mantissa, scale }
}

/// The rows as text, for failure reasons.
pub(crate) fn describe_rows(rows: &[Vec<Cell>]) -> String {
    let row = |cells: &Vec<Cell>| {
        let values: Vec<String> = cells.iter().map(describe_cell).collect();
        format!("({})", values.join(", "))
    };
    let rows: Vec<String> = rows.iter().map(row).collect();
    format!("[{}]", rows.join(", "))
}

fn describe_cell(cell: &Cell) -> String {
    match cell {
        Cell::Null => "NULL".to_owned(),
        Cell::Exact { mantissa, scale } => describe_exact(*mantissa, *scale),
        Cell::Float(float) => format!("{float:?}"),
        Cell::Text(text) => format!("{text:?}"),
    }
}

pub(crate) fn describe_exact(mantissa: i128, scale: u32) -> String {
    let digits = mantissa.unsigned_abs().to_string();
    let sign = if mantissa < 0 { "-" } else { "" };
    let Ok(scale) = usize::try_from(scale) else {
        return format!("{sign}{digits}e-{scale}");
    };
    if scale == 0 {
        return format!("{sign}{digits}");
    }
    let padded = format!("{digits:0>width$}", width = scale + 1);
    let (whole, fraction) = padded.split_at(padded.len() - scale);
    format!("{sign}{whole}.{fraction}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_numbers_are_described_with_their_scale() {
        assert_eq!(describe_exact(-5, 2), "-0.05");
        assert_eq!(describe_exact(3075, 2), "30.75");
        assert_eq!(describe_exact(45, 0), "45");
    }

    #[test]
    fn cs_2_4a_exact_numbers_ignore_trailing_fraction_zeros() {
        assert_eq!(exact_of_text("45.00"), exact_of_text("45"));
        assert_eq!(exact_of_text("-0.50"), Some(exact_cell(-5, 1)));
        assert_eq!(exact_of_text("1e3"), None);
        assert_eq!(exact_of_text(".5"), None);
    }

    fn float_type() -> LogicalType {
        LogicalType::Float {
            bits: menura_contracts::types::common::FloatBits::SixtyFour,
        }
    }

    fn float_of(text: &str) -> Option<f64> {
        match expected_cell(&CsvField::Unquoted(text.to_owned()), &float_type()) {
            Ok(Cell::Float(value)) => Some(value),
            _ => None,
        }
    }

    fn quoted_float(text: &str) -> Result<Cell, String> {
        expected_cell(&CsvField::Quoted(text.to_owned()), &float_type())
    }

    #[test]
    fn cs_2_4a_a_quoted_nan_is_not_a_float() {
        let reason = quoted_float("NaN").unwrap_err();
        assert!(reason.contains("is not a float"), "{reason}");
    }

    #[test]
    fn cs_2_4a_a_quoted_infinity_is_not_a_float() {
        assert!(quoted_float("Infinity").is_err());
        assert!(quoted_float("-Infinity").is_err());
        assert_eq!(quoted_float("2.5"), Ok(Cell::Float(2.5)));
    }

    #[test]
    fn cs_2_4a_nan_and_infinities_are_read_in_their_spelling_only() {
        assert!(float_of("NaN").is_some_and(f64::is_nan));
        assert_eq!(float_of("Infinity"), Some(f64::INFINITY));
        assert_eq!(float_of("-Infinity"), Some(f64::NEG_INFINITY));
        assert_eq!(float_of("2.5"), Some(2.5));
        for other in [
            "nan",
            "-NaN",
            "inf",
            "-inf",
            "infinity",
            "+Infinity",
            "1e999",
        ] {
            assert_eq!(float_of(other), None, "{other}");
        }
    }

    #[test]
    fn cs_2_4a_a_nan_equals_a_nan_only() {
        assert!(floats_equal(f64::NAN, f64::NAN, None));
        assert!(floats_equal(f64::NAN, -f64::NAN, Some(0.1)));
        assert!(!floats_equal(f64::NAN, 1.0, None));
        assert!(!floats_equal(f64::INFINITY, f64::NAN, Some(0.1)));
    }

    #[test]
    fn cs_2_4a_an_infinity_equals_only_the_same_infinity() {
        assert!(floats_equal(f64::INFINITY, f64::INFINITY, None));
        assert!(floats_equal(
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
            Some(0.1)
        ));
        assert!(!floats_equal(f64::INFINITY, f64::NEG_INFINITY, Some(0.1)));
        assert!(!floats_equal(f64::INFINITY, f64::MAX, Some(0.1)));
    }

    #[test]
    fn cs_2_4_finite_floats_are_equal_within_the_tolerance_or_exactly() {
        assert!(floats_equal(1.0, 1.05, Some(0.1)));
        assert!(!floats_equal(1.0, 1.05, None));
        assert!(floats_equal(0.5, 0.5, None));
    }
}
