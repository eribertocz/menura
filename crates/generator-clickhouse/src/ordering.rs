//! Comparisons and ordering with `DuckDB`'s semantics where `ClickHouse`'s differ (E6-7.14): a
//! float NaN equals NaN and is greater than every other value, and a `uuid` compares and sorts
//! as its canonical text.

use menura_contracts::types::common::LogicalType;

/// How the values of a type compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    /// As `ClickHouse` compares them.
    Plain,
    /// Floats: NaN equals NaN and is the greatest value.
    Float,
    /// UUIDs: as their canonical text.
    Text,
}

impl Comparison {
    /// How two values of `left` and `right` compare: as floats when either is a float, as text
    /// when either is a `uuid`.
    pub(crate) fn of(left: Option<&LogicalType>, right: Option<&LogicalType>) -> Self {
        let any =
            |test: fn(&LogicalType) -> bool| left.is_some_and(test) || right.is_some_and(test);
        if any(|logical_type| matches!(logical_type, LogicalType::Float { .. })) {
            Self::Float
        } else if any(|logical_type| matches!(logical_type, LogicalType::Uuid)) {
            Self::Text
        } else {
            Self::Plain
        }
    }
}

/// `operand`, of `logical_type`, as a side of a comparison compared as `comparison` says: a
/// decimal side, in a comparison with a float, as a `Float64`, as `DuckDB` compares a decimal
/// with a float, since `ClickHouse`'s `isNaN` reads no `Decimal`. Any other side is unchanged.
pub(crate) fn comparison_side(
    comparison: Comparison,
    operand: String,
    logical_type: Option<&LogicalType>,
) -> String {
    match (comparison, logical_type) {
        (Comparison::Float, Some(LogicalType::Decimal { .. })) => format!("toFloat64({operand})"),
        _ => operand,
    }
}

/// `left <operator> right`, compared as `comparison` says. A float compares as the pair
/// `(isNaN(x), x without NaN)`, which orders NaN last and makes two NaN equal; the pairs are
/// compared only when neither side is NULL, so a NULL still gives NULL.
pub(crate) fn compared(comparison: Comparison, left: &str, operator: &str, right: &str) -> String {
    match comparison {
        Comparison::Plain => format!("{left} {operator} {right}"),
        Comparison::Text => format!("toString({left}) {operator} toString({right})"),
        Comparison::Float => format!(
            "CASE WHEN {left} IS NULL OR {right} IS NULL THEN NULL \
             ELSE {} {operator} {} END",
            float_key(left),
            float_key(right)
        ),
    }
}

/// The ordering terms of `column`, of `logical_type`, in `direction` with NULL values where
/// `nulls` says (E6-7.15): a float first by whether it is NULL, then by whether it is NaN, so
/// that NaN sorts after every other value; a `uuid` by its text.
pub(crate) fn sort_terms(
    column: &str,
    logical_type: &LogicalType,
    direction: &str,
    nulls: &str,
) -> String {
    match logical_type {
        LogicalType::Float { .. } => float_sort_terms(column, column, direction, nulls),
        LogicalType::Uuid => format!("toString({column}) {direction} {nulls}"),
        _ => format!("{column} {direction} {nulls}"),
    }
}

/// The keys of `column`, of `logical_type`, in the `PARTITION BY` of a window function: a
/// float as the pair of [`float_key`], so that two NaN are one partition; any other value as it
/// is. NULL keys are one partition (E6-7.4).
pub(crate) fn partition_terms(column: &str, logical_type: &LogicalType) -> String {
    match logical_type {
        LogicalType::Float { .. } => {
            format!("isNaN({column}), if(isNaN({column}), 0, {column})")
        }
        _ => column.to_owned(),
    }
}

/// The ordering terms of `column` in the `ORDER BY` of a window function, as [`sort_terms`]
/// gives them, except that a float is ordered by its value with NaN read as 0 after the NaN
/// term, so that two NaN are peers (E6-7.14). Both build the float terms with the same
/// function, so they cannot drift apart.
pub(crate) fn window_sort_terms(
    column: &str,
    logical_type: &LogicalType,
    direction: &str,
    nulls: &str,
) -> String {
    match logical_type {
        LogicalType::Float { .. } => {
            let value = format!("if(isNaN({column}), 0, {column})");
            float_sort_terms(column, &value, direction, nulls)
        }
        _ => sort_terms(column, logical_type, direction, nulls),
    }
}

/// The ordering terms of the float `column`: first by whether it is NULL, placed as `nulls`
/// says, then by whether it is NaN, so that NaN sorts after every other value, then by `value`,
/// the expression its value is ordered by.
fn float_sort_terms(column: &str, value: &str, direction: &str, nulls: &str) -> String {
    let null_direction = if nulls == "NULLS FIRST" {
        "DESC"
    } else {
        "ASC"
    };
    format!(
        "{column} IS NULL {null_direction} NULLS LAST, \
         isNaN({column}) {direction} NULLS LAST, {value} {direction} {nulls}"
    )
}

/// The pair a float compares as: `(isNaN(x), if(isNaN(x), 0, x))`.
fn float_key(value: &str) -> String {
    format!("(isNaN({value}), if(isNaN({value}), 0, {value}))")
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::common::{FloatBits, IntegerBits, LogicalType};

    use super::{
        Comparison, compared, comparison_side, partition_terms, sort_terms, window_sort_terms,
    };

    #[test]
    fn e6_7_14_nan_equals_nan_and_sorts_last() {
        let float = LogicalType::Float {
            bits: FloatBits::SixtyFour,
        };
        assert_eq!(
            compared(Comparison::of(Some(&float), None), "\"a\"", "=", "\"b\""),
            "CASE WHEN \"a\" IS NULL OR \"b\" IS NULL THEN NULL \
             ELSE (isNaN(\"a\"), if(isNaN(\"a\"), 0, \"a\")) = (isNaN(\"b\"), if(isNaN(\"b\"), 0, \"b\")) END"
        );
        assert_eq!(
            sort_terms("\"a\"", &float, "ASC", "NULLS FIRST"),
            "\"a\" IS NULL DESC NULLS LAST, isNaN(\"a\") ASC NULLS LAST, \"a\" ASC NULLS FIRST"
        );
    }

    #[test]
    fn rnk_7_4_nan_is_one_partition_and_nan_rows_are_peers() {
        let float = LogicalType::Float {
            bits: FloatBits::SixtyFour,
        };
        assert_eq!(
            partition_terms("\"a\"", &float),
            "isNaN(\"a\"), if(isNaN(\"a\"), 0, \"a\")"
        );
        assert_eq!(partition_terms("\"a\"", &LogicalType::Uuid), "\"a\"");
        assert_eq!(
            window_sort_terms("\"a\"", &float, "DESC", "NULLS LAST"),
            "\"a\" IS NULL ASC NULLS LAST, isNaN(\"a\") DESC NULLS LAST, \
             if(isNaN(\"a\"), 0, \"a\") DESC NULLS LAST"
        );
        assert_eq!(
            window_sort_terms("\"a\"", &float, "ASC", "NULLS FIRST"),
            "\"a\" IS NULL DESC NULLS LAST, isNaN(\"a\") ASC NULLS LAST, \
             if(isNaN(\"a\"), 0, \"a\") ASC NULLS FIRST"
        );
        assert_eq!(
            window_sort_terms("\"a\"", &LogicalType::Uuid, "ASC", "NULLS FIRST"),
            "toString(\"a\") ASC NULLS FIRST"
        );
    }

    #[test]
    fn e6_7_14_uuids_compare_and_sort_as_text() {
        assert_eq!(
            compared(
                Comparison::of(None, Some(&LogicalType::Uuid)),
                "\"a\"",
                "<",
                "\"b\""
            ),
            "toString(\"a\") < toString(\"b\")"
        );
        assert_eq!(
            sort_terms("\"a\"", &LogicalType::Uuid, "DESC", "NULLS LAST"),
            "toString(\"a\") DESC NULLS LAST"
        );
    }

    #[test]
    fn e6_7_14_only_a_decimal_compared_with_a_float_is_read_as_a_float() {
        let float = LogicalType::Float {
            bits: FloatBits::SixtyFour,
        };
        let decimal = LogicalType::Decimal {
            precision: 7,
            scale: 2,
        };
        let comparison = Comparison::of(Some(&decimal), Some(&float));
        let left = comparison_side(comparison, "\"a\"".to_owned(), Some(&decimal));
        let right = comparison_side(comparison, "\"b\"".to_owned(), Some(&float));
        assert_eq!(left, "toFloat64(\"a\")");
        assert_eq!(right, "\"b\"");
        let integer = LogicalType::Integer {
            bits: IntegerBits::SixtyFour,
            signed: true,
        };
        let mixed = Comparison::of(Some(&integer), Some(&float));
        assert_eq!(
            comparison_side(mixed, "\"c\"".to_owned(), Some(&integer)),
            "\"c\""
        );
        let plain = Comparison::of(Some(&decimal), Some(&decimal));
        assert_eq!(
            comparison_side(plain, "\"a\"".to_owned(), Some(&decimal)),
            "\"a\""
        );
    }
}
