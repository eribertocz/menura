//! E0F-2.2: an expression whose syntax tree is deeper than 256 levels is outside the subset,
//! and reading stops as soon as the bound is passed.

#![cfg(test)]

use menura_expressions::{ExpressionCode, ExpressionErrorKind, parse, parse_filter};

/// The levels around the innermost term of an expression of depth `depth`, which is at least 1.
fn levels_inside(depth: usize) -> usize {
    depth.checked_sub(1).expect("a depth of at least 1")
}

/// `x` inside `depth - 1` pairs of parentheses: depth `depth`.
fn parenthesized(depth: usize) -> String {
    format!(
        "{}x{}",
        "(".repeat(levels_inside(depth)),
        ")".repeat(levels_inside(depth))
    )
}

/// `depth` terms joined by `AND`: depth `depth`.
fn conjunction(depth: usize) -> String {
    vec!["x"; depth].join(" AND ")
}

/// `x` after `depth - 1` times `NOT`: depth `depth`.
fn negation(depth: usize) -> String {
    format!("{}x", "NOT ".repeat(levels_inside(depth)))
}

/// `1` after `depth - 1` prefix minus signs: depth `depth`.
fn minus(depth: usize) -> String {
    format!("{}1", "- ".repeat(levels_inside(depth)))
}

/// `x` inside `depth - 1` calls of `ABS`: depth `depth`.
fn calls(depth: usize) -> String {
    format!(
        "{}x{}",
        "ABS(".repeat(levels_inside(depth)),
        ")".repeat(levels_inside(depth))
    )
}

/// `x` inside `depth - 1` searched `CASE`s: depth `depth`.
fn cases(depth: usize) -> String {
    format!(
        "{}x{}",
        "CASE WHEN TRUE THEN ".repeat(levels_inside(depth)),
        " END".repeat(levels_inside(depth))
    )
}

/// Right-nested sums `x + (x + (… x))`: every level adds a `+` and a pair of parentheses.
fn right_sums(depth: usize) -> String {
    let pairs = levels_inside(depth) / 2;
    format!("{}x{}", "x + (".repeat(pairs), ")".repeat(pairs))
}

type Shape = fn(usize) -> String;

const SHAPES: [(&str, Shape); 6] = [
    ("parentheses", parenthesized),
    ("AND", conjunction),
    ("NOT", negation),
    ("prefix minus", minus),
    ("calls", calls),
    ("CASE", cases),
];

fn assert_too_deep(text: &str, shape: &str) {
    let error = parse(text).expect_err(shape);
    assert_eq!(error.code(), ExpressionCode::OutsideSubset, "{shape}");
    assert_eq!(
        error.kind(),
        &ExpressionErrorKind::TooDeep { maximum: 256 },
        "{shape}"
    );
    let error = parse_filter(text).expect_err(shape);
    assert_eq!(error.code(), ExpressionCode::OutsideSubset, "{shape}");
}

#[test]
fn e0f_2_2_depth_256_is_accepted() {
    for (shape, build) in SHAPES {
        let text = build(256);
        assert!(parse(&text).is_ok(), "{shape}");
        assert!(parse_filter(&text).is_ok(), "{shape}");
    }
    assert!(parse(&right_sums(255)).is_ok());
}

#[test]
fn e0f_2_2_depth_257_is_e0f_02() {
    for (shape, build) in SHAPES {
        assert_too_deep(&build(257), shape);
    }
    assert_too_deep(&right_sums(257), "right-nested sums");
}

#[test]
fn e0f_2_2_depth_counts_parentheses_and_every_construct() {
    // `(x) AND x` is depth 3, so 254 more levels around it reach 257.
    let text = format!("{}(x) AND x{}", "(".repeat(254), ")".repeat(254));
    assert_too_deep(&text, "parentheses around AND");
    let text = format!("{}(x) AND x{}", "(".repeat(253), ")".repeat(253));
    assert!(parse(&text).is_ok());
    // An aggregate with its FILTER condition, a windowed call in a filter.
    let text = format!("SUM(x) FILTER (WHERE {})", parenthesized(255));
    assert!(parse(&text).is_ok());
    let text = format!("SUM(x) FILTER (WHERE {})", parenthesized(256));
    assert_too_deep(&text, "FILTER");
    let text = format!("ROW_NUMBER() OVER (ORDER BY {}) = 1", parenthesized(254));
    assert!(parse_filter(&text).is_ok());
    let text = format!("ROW_NUMBER() OVER (ORDER BY {}) = 1", parenthesized(255));
    let error = parse_filter(&text).expect_err("windowed call");
    assert_eq!(error.code(), ExpressionCode::OutsideSubset);
}

#[test]
fn e0f_2_2_reading_stops_where_the_bound_is_passed() {
    for (shape, build) in SHAPES {
        assert_too_deep(&build(100_000), shape);
    }
    // The bound is passed before the syntax error at the end of the text.
    let text = format!("{}x", "(".repeat(100_000));
    assert_too_deep(&text, "unclosed parentheses");
    let error = parse(&format!("{} +", conjunction(300))).expect_err("AND then +");
    assert_eq!(error.code(), ExpressionCode::OutsideSubset);
}
