//! `ClickHouse` constants (E6-4.11, E6-7.12), from the value texts of the generator (CON-4).

use menura_generator::{date_text, decimal_text, float_text, integer_text, is_big_integer};
use menura_model::expression::Literal;

/// The SQL text of a model constant (E6-4.11), or `None` for a `time` or a `timestamp`
/// without time zone, which `ClickHouse` cannot express (E6-7.12). Each constant is written
/// with its E0.f type: an integer as an `Int64`, where `ClickHouse` would give a literal the
/// smallest type that holds it, and a decimal cast from its exact text, so that `ClickHouse`
/// never reads it as a float.
pub(crate) fn literal_sql(literal: &Literal) -> Option<String> {
    let text = match literal {
        Literal::Null => "NULL".to_owned(),
        Literal::Boolean(true) => "TRUE".to_owned(),
        Literal::Boolean(false) => "FALSE".to_owned(),
        Literal::Text(text) => text_sql(text),
        Literal::Integer(number) if is_big_integer(number) => {
            format!("toInt64({})", integer_text(number.digits()))
        }
        Literal::Integer(number) => format!(
            "CAST('{}' AS Decimal({}, 0))",
            integer_text(number.digits()),
            number.digits().len()
        ),
        Literal::Decimal(number) => format!(
            "CAST('{}' AS Decimal({}, {}))",
            decimal_text(number),
            number.precision(),
            number.scale()
        ),
        Literal::Float(number) => float_text(number),
        Literal::Date(date) => format!("toDate32('{}')", date_text(*date)),
        Literal::Time(_) | Literal::Timestamp(_) => return None,
    };
    Some(text)
}

/// A text constant between single quotes, with every backslash and every single quote
/// doubled: `ClickHouse` reads a backslash in a string literal as an escape character.
pub(crate) fn text_sql(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "''"))
}
