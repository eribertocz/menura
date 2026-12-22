//! E0F-12: `REGEXP_LIKE(s, pattern)`, its arguments, its typing and where a problem of its
//! pattern is located.

use menura_contracts::types::common::LogicalType;
use menura_expressions::typing::{
    Aggregates, ExpressionType, Stop, Typed, TypingCode, TypingScope, big_integer, type_expression,
};
use menura_expressions::{ExpressionCode, located_literals, parse, parse_with_literal_spans};
use menura_model::expression::Reference;

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
/// The type of `text`, where `s` and `t` are nullable text and every other reference is a
/// 64-bit integer.
fn typed(text: &str) -> Result<Typed, Stop> {
    let resolve = |reference: &Reference| -> Result<Typed, Stop> {
        let name = reference.name.text();
        if name.eq_ignore_ascii_case("s") || name.eq_ignore_ascii_case("t") {
            Ok(Typed::value(LogicalType::Text, true))
        } else {
            Ok(Typed::value(big_integer(), false))
        }
    };
    let scope = TypingScope::new(&resolve, Aggregates::NotAllowed);
    type_expression(&parse(text).expect("the text parses"), &scope)
}

#[cfg(test)]
/// The code and located literal of the typing problem of `text`.
fn problem(text: &str) -> (TypingCode, Option<usize>) {
    match typed(text) {
        Err(Stop::Problem { code, literal, .. }) => (code, literal),
        other => panic!("{text} must fail, not {other:?}"),
    }
}

#[test]
fn e0f_12_1_regexp_like_is_a_boolean_as_nullable_as_its_text() {
    let result = typed("REGEXP_LIKE(s, '^[0-9]+$')").expect("it types");
    assert_eq!(
        result.value_type,
        ExpressionType::Value(LogicalType::Boolean)
    );
    assert!(result.nullable);
    let result = typed("REGEXP_LIKE('abc', '')").expect("it types");
    assert!(!result.nullable);
}

#[test]
fn e0f_12_2_the_function_has_exactly_two_arguments() {
    for text in [
        "REGEXP_LIKE(s, 'a', 'i')",
        "REGEXP_LIKE(s)",
        "regexp_like()",
    ] {
        let error = parse(text).expect_err("the call has the wrong argument count");
        assert_eq!(error.code(), ExpressionCode::OutsideSubset, "{text}");
    }
}

#[test]
fn e0f_12_3_the_pattern_is_a_text_literal_and_the_text_is_text() {
    for text in [
        "REGEXP_LIKE(s, t)",
        "REGEXP_LIKE(s, NULL)",
        "REGEXP_LIKE(s, CONCAT('a', 'b'))",
        "REGEXP_LIKE(s, 5)",
        "REGEXP_LIKE(5, 'a')",
        "REGEXP_LIKE(n, '(')",
    ] {
        assert_eq!(problem(text).0, TypingCode::IncompatibleTypes, "{text}");
    }
}

#[test]
fn e0f_12_4_an_invalid_pattern_is_e0f_09_located_at_the_pattern() {
    assert_eq!(
        problem("REGEXP_LIKE(s, '(')"),
        (TypingCode::InvalidPattern, Some(0))
    );
    assert_eq!(
        problem("n > 1.5 AND REGEXP_LIKE(s, 'a') AND REGEXP_LIKE(LEFT(s, 2), '[a')"),
        (TypingCode::InvalidPattern, Some(3))
    );
    assert_eq!(TypingCode::InvalidPattern.as_str(), "E0F-09");
}

#[test]
fn e0f_12_4_the_pattern_is_a_located_literal_with_its_span() {
    let text = "n > 1 AND s <> 'x' AND REGEXP_LIKE(s, ('(')) AND n < 2";
    let (tree, spans) = parse_with_literal_spans(text).expect("the text parses");
    assert_eq!(located_literals(&tree).len(), spans.len());
    let written: Vec<&str> = spans
        .iter()
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(written, ["1", "'('", "2"]);
}

#[test]
fn e0f_12_4_a_text_literal_elsewhere_is_not_located() {
    let (tree, spans) =
        parse_with_literal_spans("REGEXP_LIKE('a', t) AND s = 'b'").expect("the text parses");
    assert!(spans.is_empty());
    assert!(located_literals(&tree).is_empty());
}
