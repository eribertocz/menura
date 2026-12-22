//! The text forms of generated values.

use crate::properties::input::Value;

/// Days in each month of 2026, a common year.
const MONTH_DAYS: [u16; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// A date of 2026 given as its day of the year, as `YYYY-MM-DD`.
#[must_use]
pub fn date_text(day_of_year: u16) -> String {
    let mut day = day_of_year.max(1);
    let mut month = 1;
    for days in MONTH_DAYS {
        if day <= days {
            break;
        }
        day -= days;
        month += 1;
    }
    format!("2026-{month:02}-{day:02}")
}

/// A decimal given as its number of hundredths, as `[-]units.hh`.
#[must_use]
pub fn decimal_text(hundredths: i64) -> String {
    let sign = if hundredths < 0 { "-" } else { "" };
    let magnitude = hundredths.unsigned_abs();
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}

/// `value` as a SQL literal of the expression subset and of `DuckDB`: `NULL`, `3`, `1.25`,
/// `'a'` (quotes doubled) or `DATE '2026-01-03'`.
#[must_use]
pub fn sql_literal(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_owned(),
        Value::Integer(number) => number.to_string(),
        Value::Decimal(hundredths) => decimal_text(*hundredths),
        Value::Text(text) => format!("'{}'", text.replace('\'', "''")),
        Value::Date(day) => format!("DATE '{}'", date_text(*day)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_decimals_are_written_exactly() {
        assert_eq!(date_text(1), "2026-01-01");
        assert_eq!(date_text(32), "2026-02-01");
        assert_eq!(date_text(365), "2026-12-31");
        assert_eq!(decimal_text(125), "1.25");
        assert_eq!(decimal_text(-5), "-0.05");
        assert_eq!(sql_literal(&Value::Text("o'k".to_owned())), "'o''k'");
        assert_eq!(sql_literal(&Value::Date(3)), "DATE '2026-01-03'");
    }
}
