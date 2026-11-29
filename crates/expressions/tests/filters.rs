//! Query filters, where a windowed call is not an error of the language (E1-3.2, E0F-2.4).

// `cfg(test)` marks the helpers as test code, where `expect` is allowed (clippy.toml).
#[cfg(test)]
mod support;

use menura_expressions::{ExpressionCode, Span, parse, parse_filter};
use menura_model::expression::{BinaryOperator, Expression, Literal, ScalarFunction};
use support::{binary, call, field, integer};

#[test]
fn e1_3_2_a_windowed_call_in_a_filter_is_recorded_and_stands_as_null() {
    let text = "ROW_NUMBER() OVER (ORDER BY orders.amount) = 1";
    let filter = parse_filter(text).unwrap();
    assert_eq!(
        filter.expression,
        binary(
            BinaryOperator::Equal,
            Expression::Literal(Literal::Null),
            integer("1")
        )
    );
    assert_eq!(filter.windowed_calls.len(), 1);
    let call = &filter.windowed_calls[0];
    assert_eq!(call.span, Span { start: 0, end: 42 });
    assert_eq!(call.operands, vec![field("orders", "amount")]);
}

#[test]
fn e1_3_2_the_operands_of_a_windowed_call_are_kept_in_written_order() {
    let cases = [
        (
            "SUM(a.x) FILTER (WHERE a.y) OVER (PARTITION BY a.z ORDER BY a.w) > 0",
            vec![
                field("a", "x"),
                field("a", "y"),
                field("a", "z"),
                field("a", "w"),
            ],
        ),
        ("COUNT(*) OVER () > 0", vec![]),
        (
            "UPPER(a.x) OVER () = 'A'",
            vec![call(ScalarFunction::Upper, vec![field("a", "x")])],
        ),
        (
            "LAG(a.x, 1) OVER (ORDER BY a.w ROWS BETWEEN a.n PRECEDING AND CURRENT ROW) > 0",
            vec![
                field("a", "x"),
                integer("1"),
                field("a", "w"),
                field("a", "n"),
            ],
        ),
    ];
    for (text, operands) in cases {
        let filter = parse_filter(text).unwrap();
        assert_eq!(filter.windowed_calls.len(), 1, "{text}");
        assert_eq!(filter.windowed_calls[0].operands, operands, "{text}");
    }
}

#[test]
fn e1_3_2_every_windowed_call_of_a_filter_is_recorded() {
    let filter =
        parse_filter("ROW_NUMBER() OVER () = 1 OR RANK() OVER (ORDER BY a.x) = 1").unwrap();
    assert_eq!(filter.windowed_calls.len(), 2);
}

#[test]
fn e1_3_2_a_filter_without_a_windowed_call_parses_as_any_expression() {
    let text = "orders.amount > 1";
    let filter = parse_filter(text).unwrap();
    assert_eq!(filter.expression, parse(text).unwrap());
    assert!(filter.windowed_calls.is_empty());
}

#[test]
fn e1_3_2_a_later_problem_of_a_windowed_filter_is_still_reported() {
    let outside = parse_filter("ROW_NUMBER() OVER () = 1 AND RANDOM() > 0").unwrap_err();
    assert_eq!(outside.code(), ExpressionCode::OutsideSubset);
    let unparsable = parse_filter("ROW_NUMBER() OVER () = = 1").unwrap_err();
    assert_eq!(unparsable.code(), ExpressionCode::Unparsable);
    let in_clause = parse_filter("ROW_NUMBER() OVER (ORDER BY RANDOM()) = 1").unwrap_err();
    assert_eq!(in_clause.code(), ExpressionCode::OutsideSubset);
    let broken_clause = parse_filter("ROW_NUMBER() OVER (ORDER BY) = 1").unwrap_err();
    assert_eq!(broken_clause.code(), ExpressionCode::Unparsable);
}

#[test]
fn e0f_2_4_outside_a_filter_a_windowed_call_is_still_an_error() {
    let error = parse("ROW_NUMBER() OVER () = 1 AND RANDOM() > 0").unwrap_err();
    assert_eq!(error.code(), ExpressionCode::OutsideSubset);
    assert_eq!(error.span(), Span { start: 0, end: 20 });
}
