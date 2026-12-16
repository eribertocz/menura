//! `check_grammar`: the grammar and the depth bound without the subset (E0F-2.2), so that a
//! problem after a construct outside the subset is still found (E1-4.11).

use menura_expressions::{ExpressionCode, ExpressionErrorKind, check_grammar, parse};

/// Texts the grammar accepts with a construct outside the subset, one per kind of check.
const OUTSIDE_SUBSET: &[&str] = &[
    "RANDOM()",
    "RANDOM(1, 2) WITHIN GROUP (ORDER BY a) FILTER (WHERE b > 1)",
    "TRY_CAST(a AS INTEGER)",
    "COUNT(DISTINCT a, b)",
    "AVG(*)",
    "AVG(DISTINCT a)",
    "SUM(a) WITHIN GROUP (ORDER BY a)",
    "PERCENTILE_CONT(0.5)",
    "PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY a, b)",
    "UPPER(*)",
    "UPPER(a) FILTER (WHERE a > 1)",
    "UPPER(a, b)",
    "USER_ATTRIBUTE(a)",
    "EXTRACT(MILLISECOND FROM a)",
    "DATE_TRUNC('fortnight', a)",
    "DATEADD(1, 2, a)",
    "CAST(a AS GEOMETRY)",
    "CAST(a AS DECIMAL(99, 2))",
    "a.b.c",
    "a.b(1)",
    "AGG(AGG(m))",
    "123456789012345678901234567890123456789012",
];

fn nested(open: &str, depth: usize, inner: &str) -> String {
    format!("{}{inner}{}", open.repeat(depth), ")".repeat(depth))
}

#[test]
fn e1_4_11_the_grammar_accepts_every_construct_outside_the_subset() {
    for text in OUTSIDE_SUBSET {
        if let Err(error) = parse(text) {
            assert_eq!(
                error.code(),
                ExpressionCode::OutsideSubset,
                "`{text}`: {error}"
            );
        }
        assert_eq!(check_grammar(text), Ok(()), "`{text}`");
    }
}

#[test]
fn e1_4_11_a_syntax_error_after_a_construct_outside_the_subset_is_found() {
    for text in OUTSIDE_SUBSET {
        let text = format!("{text} + 1 1");
        let error = check_grammar(&text).expect_err(&text);
        assert_eq!(
            error.code(),
            ExpressionCode::Unparsable,
            "`{text}`: {error}"
        );
        assert_eq!(&text[error.span().start..error.span().end], "1", "`{text}`");
    }
}

#[test]
fn e1_4_5_an_over_deep_part_after_a_construct_outside_the_subset_is_found() {
    for text in [
        format!("RANDOM() + {}", nested("(", 300, "1")),
        nested("AGG(", 300, "m"),
        nested("RANDOM(", 300, "1"),
        format!("a.b.c + {}", nested("UPPER(", 300, "1")),
    ] {
        let error = check_grammar(&text).expect_err("too deep");
        assert!(
            matches!(error.kind(), ExpressionErrorKind::TooDeep { .. }),
            "{error}"
        );
    }
}

#[test]
fn e1_4_11_the_grammar_reports_what_the_parser_reports_without_the_subset() {
    for text in [
        "1 1",
        "SUM(",
        "AGG(1 + 2)",
        "CAST(a AS 1)",
        "EXTRACT('day' FROM a)",
        "a +* b",
        nested("(", 257, "1").as_str(),
        "UPPER(a) + nested",
    ] {
        match parse(text) {
            Ok(_) => assert_eq!(check_grammar(text), Ok(()), "`{text}`"),
            Err(error) => assert_eq!(check_grammar(text), Err(error), "`{text}`"),
        }
    }
    assert_eq!(check_grammar(&nested("(", 255, "1")), Ok(()));
}

#[test]
fn e1_4_11_a_window_function_after_a_construct_outside_the_subset_is_found() {
    for (text, window) in [
        ("RANDOM() + SUM(1) OVER ()", "SUM(1) OVER ()"),
        (
            "a.b.c + FOO(*) OVER (ORDER BY a)",
            "FOO(*) OVER (ORDER BY a)",
        ),
        ("RANDOM() + SUM(1) OVER () + 1 1", "SUM(1) OVER ()"),
    ] {
        let error = check_grammar(text).expect_err(text);
        assert_eq!(
            error.kind(),
            &ExpressionErrorKind::WindowFunction,
            "`{text}`"
        );
        assert_eq!(
            &text[error.span().start..error.span().end],
            window,
            "`{text}`"
        );
    }
    let error = check_grammar("RANDOM() + 1 1 + SUM(1) OVER ()").expect_err("syntax");
    assert_eq!(error.code(), ExpressionCode::Unparsable, "{error}");
}
