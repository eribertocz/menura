//! The filter terms of a compiled plan: `date_range` bounds, order, `explain`, determinism and
//! the schema (PLN-1, PLN-9.4 to PLN-9.6).

mod filter_terms_support;
mod support;

use FilterOperator as Op;
use filter_terms_support::{
    EACH_OPERATOR, admin, compiled, compiled_with, filtered, handle, objects, operators,
    query_with, terms, terms_of, values,
};
use menura_contracts::hash_value;
use menura_core::{CompileOptions, Dialect, FilterOperator, explain};
use serde_json::{Value, json};
use support::plan;

#[test]
fn pln_9_4_a_date_range_on_a_date_field_gives_both_bounds() {
    let query = query_with(
        &json!({}),
        &json!({"date_range": {"dimension": "orders.order_date", "from": "2024-01-01", "to": "2024-01-31"}}),
    );
    let plan = compiled(&query);
    assert_eq!(
        operators(terms_of(&plan)),
        vec![FilterOperator::GreaterOrEqual, FilterOperator::LessOrEqual]
    );
    assert_eq!(
        values(&plan, &terms_of(&plan)[0]),
        vec![json!("2024-01-01")]
    );
    assert_eq!(
        values(&plan, &terms_of(&plan)[1]),
        vec![json!("2024-01-31")]
    );
    assert_eq!(
        objects(&terms_of(&plan)[0]),
        vec!["field:ORDERS.ORDER_DATE"]
    );
}

#[test]
fn pln_9_4_a_date_range_on_a_timestamp_field_reads_the_time_zone() {
    let query = query_with(
        &json!({}),
        &json!({"date_range": {"dimension": "orders.placed_at", "from": "2024-01-01", "to": "2024-01-31"}}),
    );
    let plan = compiled(&query);
    assert_eq!(
        operators(terms_of(&plan)),
        vec![FilterOperator::GreaterOrEqual, FilterOperator::Less]
    );
    assert_eq!(
        values(&plan, &terms_of(&plan)[0]),
        vec![json!("2024-01-01"), json!("Europe/Madrid")]
    );
    assert_eq!(
        values(&plan, &terms_of(&plan)[1]),
        vec![json!("2024-02-01"), json!("Europe/Madrid")]
    );
}

#[test]
fn pln_9_4_a_timestamp_range_without_upper_bound_gives_one_term() {
    let query = query_with(
        &json!({}),
        &json!({"date_range": {"dimension": "orders.placed_at", "from": "2024-01-01", "to": "9999-12-31"}}),
    );
    let terms = terms(&query);
    assert_eq!(operators(&terms), vec![FilterOperator::GreaterOrEqual]);
}

#[test]
fn pln_9_5_terms_follow_the_query_order_and_ignore_nesting() {
    let query = query_with(
        &json!({"filter": "NOT (orders.amount = 1) OR orders.amount = 1"}),
        &json!({
            "filters": ["orders.region IN ('A')", "orders.region IN ('A')"],
            "date_range": {"dimension": "orders.order_date", "from": "2024-01-01", "to": "2024-01-31"}
        }),
    );
    let plan = compiled(&query);
    assert_eq!(
        operators(terms_of(&plan)),
        vec![
            Op::Equal,
            Op::Equal,
            Op::In,
            Op::In,
            Op::GreaterOrEqual,
            Op::LessOrEqual
        ]
    );
    assert_eq!(values(&plan, &terms_of(&plan)[1]), vec![json!(1)]);
    assert_eq!(values(&plan, &terms_of(&plan)[3]), vec![json!("A")]);
}

#[test]
fn pln_9_5_a_query_without_terms_has_an_empty_list() {
    let plan = compiled(&query_with(&json!({}), &json!({})));
    assert!(terms_of(&plan).is_empty());
    let serialized = serde_json::to_value(&plan).unwrap_or(Value::Null);
    assert_eq!(serialized["filter_terms"], json!([]));
}

#[test]
fn pln_9_5_the_where_clause_of_the_sql_form_gives_terms() {
    let query = json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "UTC",
        "sql": "SELECT region, AGG(total_amount) AS total FROM shop.orders \
                WHERE amount > 20 AND region LIKE 'N%' GROUP BY ALL"
    })
    .to_string();
    let plan = compiled(&query);
    assert_eq!(
        operators(terms_of(&plan)),
        vec![FilterOperator::Greater, FilterOperator::Like]
    );
    assert_eq!(values(&plan, &terms_of(&plan)[0]), vec![json!(20)]);
    assert_eq!(objects(&terms_of(&plan)[1]), vec!["field:ORDERS.REGION"]);
}

#[test]
fn pln_9_5_explain_gives_the_terms_of_compile() {
    let query = filtered("orders.amount > 5 AND orders.region IN ('A', 'B')");
    let compiled = compiled(&query);
    let explained = plan(explain(
        &handle(),
        query.as_bytes(),
        admin().as_bytes(),
        &CompileOptions::default(),
    ));
    assert_eq!(terms_of(&explained), terms_of(&compiled));
    assert_eq!(terms_of(&compiled).len(), 2);
}

#[test]
fn pln_9_6_terms_are_deterministic_and_outside_the_plan_hash() {
    let query = filtered("orders.amount > 5");
    let first = compiled(&query);
    let second = compiled(&query);
    assert_eq!(terms_of(&first), terms_of(&second));
    assert!(!terms_of(&first).is_empty());
    let plan_hash = hash_value(&json!({
        "dialect": first.dialect,
        "data_source": first.data_source,
        "sql": first.sql,
        "parameters": first.parameters,
        "result_schema": first.result_schema,
    }));
    assert_eq!(first.cache_key.plan_hash, plan_hash);
    let key = hash_value(&json!({
        "plan_hash": first.cache_key.plan_hash,
        "security_fingerprint": first.cache_key.security_fingerprint,
        "data_versions": first.cache_key.data_versions,
    }));
    assert_eq!(first.cache_key.key, key);
}

#[test]
fn pln_9_6_clickhouse_plans_give_the_same_terms() {
    let query = filtered("orders.amount > 5 OR orders.region IN ('A', 'B')");
    let duckdb = compiled(&query);
    let clickhouse = compiled_with(&query, &admin(), Dialect::Clickhouse);
    assert_eq!(terms_of(&clickhouse), terms_of(&duckdb));
}

#[test]
fn pln_1_a_plan_with_filter_terms_validates_against_its_schema() {
    let plan = compiled(&filtered(EACH_OPERATOR));
    assert!(!terms_of(&plan).is_empty());
    let json: Value = serde_json::from_str(&menura_core::plan_json(&plan).unwrap_or_default())
        .unwrap_or(Value::Null);
    assert_eq!(json["filter_terms"][0]["operator"], json!("="));
    let validated =
        menura_contracts::validate_structure(menura_contracts::ContractKind::CompiledPlan, &json);
    assert_eq!(validated.err().map(|error| format!("{error:?}")), None);
}
