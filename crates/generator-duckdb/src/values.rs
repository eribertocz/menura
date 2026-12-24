//! `DuckDB` constants (E6-4.11), from the value texts of the generator (CON-4).

use menura_generator::{
    date_text, decimal_text, float_text, integer_text, is_big_integer, time_text,
};
use menura_model::expression::Literal;
use menura_model::internal_model::OpenEnd;

/// The SQL text of a model constant (E6-4.11). Decimals are cast from their exact text, so
/// `DuckDB` never reads them as floats.
pub(crate) fn literal_sql(literal: &Literal) -> String {
    match literal {
        Literal::Null => "NULL".to_owned(),
        Literal::Boolean(true) => "TRUE".to_owned(),
        Literal::Boolean(false) => "FALSE".to_owned(),
        Literal::Text(text) => text_sql(text),
        Literal::Integer(number) if is_big_integer(number) => integer_text(number.digits()),
        Literal::Integer(number) => format!(
            "CAST('{}' AS DECIMAL({},0))",
            integer_text(number.digits()),
            number.digits().len()
        ),
        Literal::Decimal(number) => format!(
            "CAST('{}' AS DECIMAL({},{}))",
            decimal_text(number),
            number.precision(),
            number.scale()
        ),
        Literal::Float(number) => float_text(number),
        Literal::Date(date) => format!("DATE '{}'", date_text(*date)),
        Literal::Time(time) => format!("TIME '{}'", time_text(time)),
        Literal::Timestamp(timestamp) => format!(
            "TIMESTAMP '{} {}'",
            date_text(timestamp.date),
            time_text(&timestamp.time)
        ),
    }
}

/// The text of a model `open_end` (VAL-1.2) that `DuckDB` casts to its `physical` type: the
/// date, or the date and time separated by a space, with the offset `+00` for an instant.
pub(crate) fn open_end_text(open_end: &OpenEnd) -> String {
    match open_end {
        OpenEnd::Date(date) => text_sql(&date_text(*date)),
        OpenEnd::Timestamp(timestamp) => {
            let zone = if timestamp.with_time_zone { "+00" } else { "" };
            text_sql(&format!(
                "{} {}{zone}",
                date_text(timestamp.date),
                timestamp.time
            ))
        }
    }
}

/// A text constant between single quotes, with every single quote doubled.
pub(crate) fn text_sql(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}
