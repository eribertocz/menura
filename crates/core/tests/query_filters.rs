//! The Layer 3 member `filters` and the deprecated `filter` through `compile` (QRY-3.4, QRY-3.5,
//! E1-2.4, E1-3.4), and the filter terms they give (PLN-9.1, PLN-9.5).

mod filter_terms_support;
mod support;

use filter_terms_support::{admin, handle, objects, terms_of};
use menura_core::{CompileOptions, CompileResult, CompiledPlanDocument, Diagnostic, compile};
use serde_json::{Value, json};
use support::{error, plan};

/// A query of contract 1.4.0 of `total_amount` by `orders.region`, with `members` added to its
/// `query` member and `filters` as the data of its menura extension, when given.
fn query_of(members: &Value, extension_filters: Option<&[&str]>) -> String {
    let mut query = serde_json::Map::new();
    query.insert("dimensions".to_owned(), json!(["orders.region"]));
    query.insert("metrics".to_owned(), json!(["total_amount"]));
    for (name, value) in members.as_object().into_iter().flatten() {
        query.insert(name.clone(), value.clone());
    }
    if let Some(filters) = extension_filters {
        query.insert(
            "nonportable_extensions".to_owned(),
            json!([{"vendor_name": "MENURA",
                "data": {"namespace": "menura", "version": 1, "filters": filters}}]),
        );
    }
    let query = Value::Object(query);
    json!({"contract": "menura.query", "contract_version": "1.4.0", "time_zone": "UTC",
           "query": query})
    .to_string()
}

fn compiled(query: &str) -> CompileResult {
    compile(
        &handle(),
        query.as_bytes(),
        admin().as_bytes(),
        &CompileOptions::default(),
    )
    .result
}

fn compiled_plan(query: &str) -> CompiledPlanDocument {
    plan(compiled(query))
}

fn codes(warnings: &[Diagnostic]) -> Vec<&str> {
    warnings
        .iter()
        .map(|warning| warning.code.as_str())
        .collect()
}

fn pointer(diagnostic: &Diagnostic) -> &str {
    diagnostic
        .location
        .as_ref()
        .map_or("", |location| location.pointer.as_str())
}

#[test]
fn qry_3_4_one_filters_entry_compiles_as_the_deprecated_filter_without_its_warning() {
    let listed = compiled_plan(&query_of(&json!({"filters": ["orders.amount > 10"]}), None));
    let deprecated = compiled_plan(&query_of(&json!({"filter": "orders.amount > 10"}), None));
    assert_eq!(listed.sql, deprecated.sql);
    assert_eq!(listed.parameters, deprecated.parameters);
    assert!(!codes(&listed.warnings).contains(&"WQRY-02"));
    assert!(codes(&deprecated.warnings).contains(&"WQRY-02"));
}

#[test]
fn qry_3_4_an_empty_filters_list_is_no_filter() {
    let empty = compiled_plan(&query_of(&json!({"filters": []}), None));
    let without = compiled_plan(&query_of(&json!({}), None));
    assert_eq!(empty.sql, without.sql);
    assert_eq!(empty.parameters, without.parameters);
}

#[test]
fn e1_3_4_a_second_filters_entry_is_deferred() {
    let query = query_of(
        &json!({"filters": ["orders.amount > 10", "customers.email IS NOT NULL"]}),
        None,
    );
    let error = error(compiled(&query));
    assert_eq!(error.errors[0].code, "E_DEFERRED_MULTIPLE_FILTERS");
    assert_eq!(pointer(&error.errors[0]), "/query/filters/1");
}

#[test]
fn e1_3_4_a_filters_entry_that_does_not_parse_comes_before_the_deferred_entry() {
    let query = query_of(
        &json!({"filters": ["orders.amount > 10", "orders.amount >"]}),
        None,
    );
    let error = error(compiled(&query));
    assert_eq!(error.errors[0].code, "E0F-01");
    assert_eq!(pointer(&error.errors[0]), "/query/filters/1");
}

#[test]
fn qry_3_5_filter_and_filters_together_are_an_invalid_query() {
    let query = query_of(
        &json!({"filter": "orders.amount > 10", "filters": []}),
        None,
    );
    let error = error(compiled(&query));
    assert_eq!(error.errors[0].code, "E_INVALID_QUERY");
    assert_eq!(pointer(&error.errors[0]), "/query/filter");
}

#[test]
fn qry_3_5_the_deprecated_filter_warns_wqry_02_at_its_member_with_its_removal() {
    let plan = compiled_plan(&query_of(&json!({"filter": "orders.amount > 10"}), None));
    let warning = plan
        .warnings
        .iter()
        .find(|warning| warning.code == "WQRY-02")
        .unwrap();
    assert_eq!(pointer(warning), "/query/filter");
    let written = serde_json::to_value(warning).unwrap();
    assert_eq!(written["removal"], json!("2.0.0"));
}

#[test]
fn e1_2_4_wqry_02_follows_every_wqry_01_and_wqry_03() {
    let mut query: Value = serde_json::from_str(&query_of(
        &json!({"filter": "orders.amount > 10"}),
        Some(&["customers.email IS NOT NULL"]),
    ))
    .unwrap();
    query["contract"] = json!("semantic_compiler.query");
    query["query"]["nonportable_extensions"][0]["vendor_name"] = json!("COMMON");
    let plan = compiled_plan(&query.to_string());
    let query_warnings: Vec<&str> = codes(&plan.warnings)
        .into_iter()
        .filter(|code| code.starts_with("WQRY"))
        .collect();
    assert_eq!(query_warnings, vec!["WQRY-01", "WQRY-03", "WQRY-02"]);
}

#[test]
fn pln_9_5_filter_terms_read_the_filters_entry_then_the_extension_filters() {
    let query = query_of(
        &json!({"filters": ["orders.amount = 5"]}),
        Some(&["customers.email = 'a'", "orders.region = 'NORTH'"]),
    );
    let plan = compiled_plan(&query);
    let objects: Vec<Vec<&str>> = terms_of(&plan).iter().map(objects).collect();
    assert_eq!(
        objects,
        vec![
            vec!["field:ORDERS.AMOUNT"],
            vec!["field:CUSTOMERS.EMAIL"],
            vec!["field:ORDERS.REGION"],
        ]
    );
}
