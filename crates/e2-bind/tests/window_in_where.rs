//! E2-5 row 7: a filter with a windowed call is `E_WINDOW_IN_WHERE` (E1-3.2, E0F-2.4), after
//! the rows before it have read the call's operands.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_e2_bind::BindCode;
use menura_model::expression::{BinaryOperator, Expression, Literal, ScalarFunction};
use menura_representations::query_tree::{QueryFilter, QueryTreeParts, QueryWindowedCall};

use support::query::{column, count_rows_filter, dimension, filter, tree};
use support::{diagnostic, first_error};

const ANALYST: &[&str] = &["analyst"];
const FIRST: &str = "/query/nonportable_extensions/0/data/filters/0";
const SECOND: &str = "/query/nonportable_extensions/0/data/filters/1";

/// The tree of `ROW_NUMBER() OVER (ORDER BY operands…) = 1` at `pointer`: the windowed call
/// stands as `COALESCE(NULL, operands…)`.
fn windowed(pointer: &str, operands: Vec<Expression>) -> QueryFilter {
    windowed_then(pointer, operands, None)
}

/// As [`windowed`], then `AND later`.
fn windowed_then(
    pointer: &str,
    operands: Vec<Expression>,
    later: Option<Expression>,
) -> QueryFilter {
    let call = Expression::Function {
        function: ScalarFunction::Coalesce,
        arguments: std::iter::once(Expression::Literal(Literal::Null))
            .chain(operands)
            .collect(),
    };
    let comparison = Expression::Binary {
        operator: BinaryOperator::Equal,
        left: Box::new(call),
        right: Box::new(Expression::Literal(Literal::Text("1".to_owned()))),
    };
    let expression = match later {
        Some(later) => Expression::Binary {
            operator: BinaryOperator::And,
            left: Box::new(comparison),
            right: Box::new(later),
        },
        None => comparison,
    };
    let mut windowed = filter(pointer, expression);
    windowed.windowed_calls = vec![QueryWindowedCall {
        text: "ROW_NUMBER() OVER (ORDER BY orders.region)".to_owned(),
    }];
    windowed
}

fn first_error_of(filters: Vec<QueryFilter>) -> (BindCode, String) {
    let query = tree(
        vec![dimension(0, "orders.region")],
        vec![],
        QueryTreeParts {
            filters,
            ..QueryTreeParts::default()
        },
    );
    first_error(&query, ANALYST)
}

/// `orders.region = customers.region`: a filter over two datasets.
fn cross_dataset() -> Expression {
    Expression::Binary {
        operator: BinaryOperator::Equal,
        left: Box::new(column("orders.region")),
        right: Box::new(column("customers.region")),
    }
}

#[test]
fn e1_3_2_a_windowed_call_in_a_filter_is_window_in_where() {
    let windowed = windowed(FIRST, vec![column("orders.region")]);
    let query = tree(
        vec![dimension(0, "orders.region")],
        vec![],
        QueryTreeParts {
            filters: vec![windowed],
            ..QueryTreeParts::default()
        },
    );
    let found = diagnostic(&query, ANALYST);
    assert_eq!(found.code, BindCode::WindowInWhere);
    assert_eq!(found.code.as_str(), "E_WINDOW_IN_WHERE");
    assert_eq!(found.location.pointer(), FIRST);
    assert!(
        found
            .message
            .contains("ROW_NUMBER() OVER (ORDER BY orders.region)"),
        "{}",
        found.message
    );
}

#[test]
fn e1_3_2_an_unknown_name_in_a_windowed_call_is_name_not_found() {
    assert_eq!(
        first_error_of(vec![windowed(FIRST, vec![column("orders.colour")])]),
        (BindCode::NameNotFound, FIRST.to_owned())
    );
}

#[test]
fn e1_3_2_an_aggregate_in_a_windowed_call_is_aggregate_in_where() {
    assert_eq!(
        first_error_of(vec![windowed(FIRST, vec![count_rows_filter()])]),
        (BindCode::AggregateInWhere, FIRST.to_owned())
    );
}

#[test]
fn e1_3_2_window_in_where_comes_before_cross_dataset_filter() {
    assert_eq!(
        first_error_of(vec![
            filter(FIRST, cross_dataset()),
            windowed(SECOND, vec![column("customers.region")]),
        ]),
        (BindCode::WindowInWhere, SECOND.to_owned())
    );
}

#[test]
fn e1_3_2_aggregate_in_where_comes_before_window_in_where() {
    assert_eq!(
        first_error_of(vec![
            windowed(FIRST, vec![column("orders.region")]),
            filter(SECOND, count_rows_filter()),
        ]),
        (BindCode::AggregateInWhere, SECOND.to_owned())
    );
}

#[test]
fn e2_5_3_names_inside_a_windowed_call_are_resolved_in_text_order() {
    let query = tree(
        vec![dimension(0, "orders.region")],
        vec![],
        QueryTreeParts {
            filters: vec![windowed_then(
                FIRST,
                vec![column("orders.colour")],
                Some(column("orders.shade")),
            )],
            ..QueryTreeParts::default()
        },
    );
    let found = diagnostic(&query, ANALYST);
    assert_eq!(found.code, BindCode::NameNotFound);
    assert!(found.message.contains("colour"), "{}", found.message);
    assert!(!found.message.contains("shade"), "{}", found.message);
}
