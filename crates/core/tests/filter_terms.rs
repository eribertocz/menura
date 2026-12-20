//! The filter terms of a compiled plan, which comparisons give terms and what each term holds
//! (PLN-9.1 to PLN-9.3).

mod filter_terms_support;
mod support;

use FilterOperator as Op;
use filter_terms_support::{
    EACH_OPERATOR, analyst, compiled, compiled_with, filtered, objects, operators, query_with,
    terms, terms_of, values,
};
use menura_core::{Dialect, FilterOperator};
use serde_json::{Value, json};

#[test]
fn pln_9_1_each_operator_gives_a_term() {
    let terms = terms(&filtered(EACH_OPERATOR));
    assert_eq!(
        operators(&terms),
        vec![
            Op::Equal,
            Op::NotEqual,
            Op::Less,
            Op::LessOrEqual,
            Op::Greater,
            Op::GreaterOrEqual,
            Op::In,
            Op::NotIn,
            Op::Between,
            Op::NotBetween,
            Op::Like,
            Op::NotLike,
            Op::IsNull,
            Op::IsNotNull,
        ]
    );
    for term in &terms {
        assert!(!term.inlined);
        assert_eq!(term.objects.len(), 1);
    }
}

#[test]
fn pln_9_3_each_term_points_at_the_values_of_its_value_side() {
    let plan = compiled(&filtered(EACH_OPERATOR));
    let all_values: Vec<Vec<Value>> = terms_of(&plan)
        .iter()
        .map(|term| values(&plan, term))
        .collect();
    assert_eq!(
        all_values,
        vec![
            vec![json!(1)],
            vec![json!(2)],
            vec![json!(3)],
            vec![json!(4)],
            vec![json!(5)],
            vec![json!(6)],
            vec![json!("A"), json!("B")],
            vec![json!("C")],
            vec![json!(7), json!(8)],
            vec![json!(9), json!(10)],
            vec![json!("N%")],
            vec![json!("S%")],
            vec![],
            vec![],
        ]
    );
}

#[test]
fn pln_9_1_comparisons_without_exactly_one_field_side_are_not_terms() {
    let terms = terms(&filtered(
        "orders.amount > orders.order_id OR 1 = 1 OR orders.region ILIKE 'n%' \
         OR orders.region NOT ILIKE 's%' OR orders.amount IS DISTINCT FROM 3 \
         OR 5 IN (orders.amount, orders.order_id) OR 5 BETWEEN orders.amount AND orders.order_id \
         OR 'N%' LIKE orders.region OR orders.amount = 11",
    ));
    assert_eq!(terms.len(), 1);
    assert_eq!(terms[0].operator, FilterOperator::Equal);
}

#[test]
fn pln_9_1_a_value_side_with_user_attribute_is_not_a_term() {
    let terms = terms(&filtered(
        "orders.region = USER_ATTRIBUTE('home_region') OR orders.amount = 12",
    ));
    assert_eq!(operators(&terms), vec![FilterOperator::Equal]);
    assert_eq!(objects(&terms[0]), vec!["field:ORDERS.AMOUNT"]);
}

#[test]
fn pln_9_1_row_policies_and_join_conditions_give_no_term() {
    let query = query_with(
        &json!({"dimensions": ["customers.email"], "filter": "orders.amount > 13"}),
        &json!({}),
    );
    let plan = compiled_with(&query, &analyst(), Dialect::Duckdb);
    assert_eq!(operators(terms_of(&plan)), vec![FilterOperator::Greater]);
    assert_eq!(values(&plan, &terms_of(&plan)[0]), vec![json!(13)]);
    let unfiltered = query_with(&json!({"dimensions": ["customers.email"]}), &json!({}));
    let plan = compiled_with(&unfiltered, &analyst(), Dialect::Duckdb);
    assert!(terms_of(&plan).is_empty());
}

#[test]
fn pln_9_2_a_function_over_several_fields_lists_each_field() {
    let query = query_with(
        &json!({"filter": "orders.order_id + orders.amount > 5 OR COALESCE(orders.region, 'x') = 'y'"}),
        &json!({"filters": ["customers.email LIKE '%@example.com'"]}),
    );
    let terms = terms(&query);
    assert_eq!(
        objects(&terms[0]),
        vec!["field:ORDERS.AMOUNT", "field:ORDERS.ORDER_ID"]
    );
    assert_eq!(objects(&terms[1]), vec!["field:ORDERS.REGION"]);
    assert_eq!(objects(&terms[2]), vec!["field:CUSTOMERS.EMAIL"]);
}

#[test]
fn pln_9_3_a_value_on_the_left_mirrors_the_operator() {
    let plan = compiled(&filtered(
        "5 < orders.amount OR 6 >= orders.amount OR orders.amount != 7",
    ));
    assert_eq!(
        operators(terms_of(&plan)),
        vec![
            FilterOperator::Greater,
            FilterOperator::LessOrEqual,
            FilterOperator::NotEqual,
        ]
    );
    assert_eq!(values(&plan, &terms_of(&plan)[0]), vec![json!(5)]);
    assert_eq!(objects(&terms_of(&plan)[1]), vec!["field:ORDERS.AMOUNT"]);
}

#[test]
fn pln_9_3_an_inlined_literal_has_no_position() {
    let plan = compiled(&filtered(
        "orders.amount = ROUND(5.25, 1) OR orders.region = NULL",
    ));
    let rounded = &terms_of(&plan)[0];
    assert!(rounded.inlined);
    assert_eq!(values(&plan, rounded), vec![json!("5.25")]);
    let null = &terms_of(&plan)[1];
    assert!(null.inlined);
    assert!(null.parameters.is_empty());
}

#[test]
fn pln_9_3_shared_parameters_of_the_value_side_are_listed() {
    let plan = compiled(&filtered(
        "orders.order_date = CURRENT_DATE OR orders.order_date > CURRENT_DATE",
    ));
    let first = &terms_of(&plan)[0];
    assert_eq!(values(&plan, first), vec![json!("2024-03-15")]);
    assert_eq!(terms_of(&plan)[1].parameters, first.parameters);
}
