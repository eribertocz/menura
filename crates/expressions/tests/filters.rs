//! Query filters, where a windowed call is not an error of the language (E1-3.2, E0F-2.4).

// `cfg(test)` marks the helpers as test code, where `expect` is allowed (clippy.toml).
#[cfg(test)]
mod support;

use menura_expressions::{ExpressionCode, Span, parse, parse_filter};
use menura_model::expression::{BinaryOperator, Expression, Literal, ScalarFunction};
use support::{binary, call, field, integer};

/// The node a windowed call reading `operands` stands as: `COALESCE(NULL, operands…)`.
fn windowed(operands: Vec<Expression>) -> Expression {
    call(
        ScalarFunction::Coalesce,
        std::iter::once(Expression::Literal(Literal::Null))
            .chain(operands)
            .collect(),
    )
}

/// The left operand of the comparison `text` parses to.
#[cfg(test)]
fn left_operand(text: &str) -> Expression {
    match parse_filter(text).unwrap().expression {
        Expression::Binary { left, .. } => *left,
        other => panic!("expected a comparison, got {other:?}"),
    }
}

#[test]
fn e1_3_2_a_windowed_call_in_a_filter_is_recorded_and_stands_as_its_operands() {
    let text = "ROW_NUMBER() OVER (ORDER BY orders.amount) = 1";
    let filter = parse_filter(text).unwrap();
    assert_eq!(
        filter.expression,
        binary(
            BinaryOperator::Equal,
            windowed(vec![field("orders", "amount")]),
            integer("1")
        )
    );
    assert_eq!(filter.windowed_calls.len(), 1);
    assert_eq!(filter.windowed_calls[0].span, Span { start: 0, end: 42 });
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
        assert_eq!(
            parse_filter(text).unwrap().windowed_calls.len(),
            1,
            "{text}"
        );
        assert_eq!(left_operand(text), windowed(operands), "{text}");
    }
}

#[test]
fn e1_3_2_a_windowed_call_keeps_its_place_in_the_tree() {
    let filter = parse_filter("a.x > 0 AND RANK() OVER (ORDER BY a.y) = 1").unwrap();
    let Expression::Binary { left, right, .. } = filter.expression else {
        panic!("expected AND");
    };
    assert_eq!(
        *left,
        binary(BinaryOperator::Greater, field("a", "x"), integer("0"))
    );
    assert_eq!(
        *right,
        binary(
            BinaryOperator::Equal,
            windowed(vec![field("a", "y")]),
            integer("1")
        )
    );
}

#[test]
fn e0f_9_4_an_unlisted_function_with_plain_arguments_and_over_is_a_windowed_call() {
    for text in [
        "LISTAGG(a.x, ',') OVER () = 'a'",
        "MEDIAN(a.x) FILTER (WHERE a.y) OVER () > 0",
    ] {
        assert_eq!(
            parse_filter(text).unwrap().windowed_calls.len(),
            1,
            "{text}"
        );
    }
}

#[test]
fn e0f_9_4_a_call_form_outside_the_subset_stays_outside_with_over() {
    for text in [
        "MEDIAN(DISTINCT a.x) OVER () > 0",
        "AVG(DISTINCT a.x) OVER () > 0",
        "MEDIAN(*) OVER () > 0",
        "AVG(*) OVER () > 0",
        "MODE(a.x) WITHIN GROUP (ORDER BY a.y) OVER () > 0",
        "LISTAGG(DISTINCT a.x) OVER () > 0",
        "LISTAGG(*) OVER () > 0",
        "LISTAGG(a.x) FILTER (WHERE a.y) OVER () > 0",
        "UPPER(a.x) FILTER (WHERE a.y) OVER () = 'A'",
    ] {
        let error = parse_filter(text).unwrap_err();
        assert_eq!(error.code(), ExpressionCode::OutsideSubset, "{text}");
        assert_eq!(
            parse(text).unwrap_err().code(),
            ExpressionCode::OutsideSubset
        );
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
