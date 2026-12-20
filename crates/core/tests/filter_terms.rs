//! The filter terms of a compiled plan (PLN-9): which comparisons of the query's filters give
//! a term, the fields and operator of each, and the plan parameters its value side reads.

mod support;

use FilterOperator as Op;
use menura_contracts::hash_value;
use menura_core::{
    CompileOptions, CompiledPlanDocument, Dialect, FilterOperator, FilterTerm, Handle, LoadOptions,
    compile, explain,
};
use serde_json::{Value, json};
use support::{context, handle_with, plan};

const MODEL: &str = include_str!("fixtures/filter_terms/model.yaml");
const CATALOG_SCHEMA: &str = include_str!("fixtures/filter_terms/catalog-schema.json");

fn handle() -> Handle {
    handle_with(MODEL, CATALOG_SCHEMA, None, &LoadOptions::default())
}

/// An administrator, to whom no row policy applies.
fn admin() -> String {
    context(
        "admin-1",
        &["admin"],
        r#"{"regions": ["NORTH"], "home_region": "NORTH"}"#,
    )
}

/// An analyst, to whom the row policy `region_scope` applies.
fn analyst() -> String {
    context(
        "analyst-1",
        &["analyst"],
        r#"{"regions": ["NORTH"], "home_region": "NORTH"}"#,
    )
}

/// A query of `total_amount` by `orders.region` with `members` added to its `query` member
/// and `extension` as the data of its menura extension, when not empty.
fn query_with(members: &Value, extension: &Value) -> String {
    let mut query = json!({"dimensions": ["orders.region"], "metrics": ["total_amount"]});
    for (name, value) in members.as_object().into_iter().flatten() {
        query[name] = value.clone();
    }
    if extension.as_object().is_some_and(|data| !data.is_empty()) {
        let mut data = json!({"namespace": "menura", "version": 1});
        for (name, value) in extension.as_object().into_iter().flatten() {
            data[name] = value.clone();
        }
        query["nonportable_extensions"] = json!([{"vendor_name": "COMMON", "data": data}]);
    }
    json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "Europe/Madrid",
        "reference_time": "2024-03-15T10:00:00+00:00",
        "query": query
    })
    .to_string()
}

/// A query whose `filter` is `filter`.
fn filtered(filter: &str) -> String {
    query_with(&json!({"filter": filter}), &json!({}))
}

fn compiled_with(query: &str, context: &str, dialect: Dialect) -> CompiledPlanDocument {
    let options = CompileOptions {
        dialect,
        ..CompileOptions::default()
    };
    plan(compile(&handle(), query.as_bytes(), context.as_bytes(), &options).result)
}

fn compiled(query: &str) -> CompiledPlanDocument {
    compiled_with(query, &admin(), Dialect::Duckdb)
}

/// The filter terms of `plan`, which every compiled plan writes (PLN-9.5).
fn terms_of(plan: &CompiledPlanDocument) -> &[FilterTerm] {
    assert!(
        plan.filter_terms.is_some(),
        "every compiled plan writes filter_terms"
    );
    plan.filter_terms.as_deref().unwrap_or_default()
}

fn terms(query: &str) -> Vec<FilterTerm> {
    terms_of(&compiled(query)).to_vec()
}

/// The values of the parameters `term` points at.
fn values(plan: &CompiledPlanDocument, term: &FilterTerm) -> Vec<Value> {
    term.parameters
        .iter()
        .map(|position| {
            plan.parameters
                .iter()
                .find(|parameter| parameter.position == *position)
                .map_or(Value::Null, |parameter| parameter.value.clone())
        })
        .collect()
}

fn operators(terms: &[FilterTerm]) -> Vec<FilterOperator> {
    terms.iter().map(|term| term.operator).collect()
}

fn objects(term: &FilterTerm) -> Vec<&str> {
    term.objects.iter().map(String::as_str).collect()
}

/// A filter with each operator of PLN-9.1 once, in the order of the list.
const EACH_OPERATOR: &str = "orders.amount = 1 OR orders.amount <> 2 OR orders.amount < 3 \
     OR orders.amount <= 4 OR orders.amount > 5 OR orders.amount >= 6 \
     OR orders.region IN ('A', 'B') OR orders.region NOT IN ('C') \
     OR orders.amount BETWEEN 7 AND 8 OR orders.amount NOT BETWEEN 9 AND 10 \
     OR orders.region LIKE 'N%' OR orders.region NOT LIKE 'S%' \
     OR orders.region IS NULL OR orders.region IS NOT NULL";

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
