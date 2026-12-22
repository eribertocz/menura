//! The model, documents and helpers shared by the filter-term tests (PLN-9).

#![cfg(test)]
#![allow(
    dead_code,
    reason = "each filter-term test file uses a different part of the shared helpers"
)]

use menura_core::{
    CompileOptions, CompiledPlanDocument, Dialect, FilterOperator, FilterTerm, Handle, LoadOptions,
    compile,
};
use serde_json::{Value, json};

use crate::support::{context, handle_with, plan};

pub(crate) const MODEL: &str = include_str!("../fixtures/filter_terms/model.yaml");
pub(crate) const CATALOG_SCHEMA: &str =
    include_str!("../fixtures/filter_terms/catalog-schema.json");

pub(crate) fn handle() -> Handle {
    handle_with(MODEL, CATALOG_SCHEMA, None, &LoadOptions::default())
}

/// An administrator, to whom no row policy applies.
pub(crate) fn admin() -> String {
    context(
        "admin-1",
        &["admin"],
        r#"{"regions": ["NORTH"], "home_region": "NORTH"}"#,
    )
}

/// An analyst, to whom the row policy `region_scope` applies.
pub(crate) fn analyst() -> String {
    context(
        "analyst-1",
        &["analyst"],
        r#"{"regions": ["NORTH"], "home_region": "NORTH"}"#,
    )
}

/// A query of `total_amount` by `orders.region` with `members` added to its `query` member
/// and `extension` as the data of its menura extension, when not empty.
pub(crate) fn query_with(members: &Value, extension: &Value) -> String {
    let mut query = json!({"dimensions": ["orders.region"], "metrics": ["total_amount"]});
    for (name, value) in members.as_object().into_iter().flatten() {
        query[name] = value.clone();
    }
    if extension.as_object().is_some_and(|data| !data.is_empty()) {
        let mut data = json!({"namespace": "menura", "version": 1});
        for (name, value) in extension.as_object().into_iter().flatten() {
            data[name] = value.clone();
        }
        query["nonportable_extensions"] = json!([{"vendor_name": "MENURA", "data": data}]);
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
pub(crate) fn filtered(filter: &str) -> String {
    query_with(&json!({"filter": filter}), &json!({}))
}

pub(crate) fn compiled_with(query: &str, context: &str, dialect: Dialect) -> CompiledPlanDocument {
    let options = CompileOptions {
        dialect,
        ..CompileOptions::default()
    };
    plan(compile(&handle(), query.as_bytes(), context.as_bytes(), &options).result)
}

pub(crate) fn compiled(query: &str) -> CompiledPlanDocument {
    compiled_with(query, &admin(), Dialect::Duckdb)
}

/// The filter terms of `plan`, which every compiled plan writes (PLN-9.5).
pub(crate) fn terms_of(plan: &CompiledPlanDocument) -> &[FilterTerm] {
    assert!(
        plan.filter_terms.is_some(),
        "every compiled plan writes filter_terms"
    );
    plan.filter_terms.as_deref().unwrap_or_default()
}

pub(crate) fn terms(query: &str) -> Vec<FilterTerm> {
    terms_of(&compiled(query)).to_vec()
}

/// The values of the parameters `term` points at.
pub(crate) fn values(plan: &CompiledPlanDocument, term: &FilterTerm) -> Vec<Value> {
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

pub(crate) fn operators(terms: &[FilterTerm]) -> Vec<FilterOperator> {
    terms.iter().map(|term| term.operator).collect()
}

pub(crate) fn objects(term: &FilterTerm) -> Vec<&str> {
    term.objects.iter().map(String::as_str).collect()
}

/// A filter with each operator of PLN-9.1 once, in the order of the list.
pub(crate) const EACH_OPERATOR: &str = "orders.amount = 1 OR orders.amount <> 2 OR orders.amount < 3 \
     OR orders.amount <= 4 OR orders.amount > 5 OR orders.amount >= 6 \
     OR orders.region IN ('A', 'B') OR orders.region NOT IN ('C') \
     OR orders.amount BETWEEN 7 AND 8 OR orders.amount NOT BETWEEN 9 AND 10 \
     OR orders.region LIKE 'N%' OR orders.region NOT LIKE 'S%' \
     OR orders.region IS NULL OR orders.region IS NOT NULL";
