//! The `shop` model of the compile tests, its documents and helpers that read a compile result.

#![cfg(test)]
#![allow(
    dead_code,
    reason = "each test file uses a different part of the shared support module"
)]

use menura_core::{
    CompileErrorDocument, CompileOptions, CompileResult, CompiledPlanDocument, Handle, LoadOptions,
    compile, load,
};

/// The model: `orders` with the `region_scope` row policy for `analyst`, and `customers`.
pub(crate) const MODEL: &str = include_str!("../fixtures/shop/model.yaml");
/// The catalog schema of the model, whose `document_id.origin` is `warehouse:shop`.
pub(crate) const CATALOG_SCHEMA: &str = include_str!("../fixtures/shop/catalog-schema.json");

/// The handle of the model, without catalog state.
pub(crate) fn handle() -> Handle {
    handle_with(MODEL, CATALOG_SCHEMA, None, &LoadOptions::default())
}

/// The handle of `model` against `catalog_schema`, with `state` when given.
pub(crate) fn handle_with(
    model: &str,
    catalog_schema: &str,
    state: Option<&str>,
    options: &LoadOptions,
) -> Handle {
    load(
        model.as_bytes(),
        catalog_schema.as_bytes(),
        state.map(str::as_bytes),
        options,
    )
    .unwrap()
}

/// A query document of the wide-table form whose `query` member is `query`.
pub(crate) fn query(query: &str) -> String {
    format!(
        r#"{{"contract": "menura.query", "contract_version": "1.1.0", "time_zone": "UTC",
            "query": {query}}}"#
    )
}

/// The query of `total_amount` by `orders.region`.
pub(crate) fn amount_by_region() -> String {
    query(r#"{"dimensions": ["orders.region"], "metrics": ["total_amount"]}"#)
}

/// A security context with `subject`, `roles` and the `attributes` object text.
pub(crate) fn context(subject: &str, roles: &[&str], attributes: &str) -> String {
    let roles: Vec<String> = roles.iter().map(|role| format!("\"{role}\"")).collect();
    format!(
        r#"{{"contract": "menura.security_context", "contract_version": "1.1.0",
            "subject": "{subject}", "roles": [{}], "attributes": {attributes}}}"#,
        roles.join(", ")
    )
}

/// An analyst who sees the regions `NORTH` and `SOUTH`.
pub(crate) fn analyst() -> String {
    context(
        "analyst-1",
        &["analyst"],
        r#"{"regions": ["NORTH", "SOUTH"]}"#,
    )
}

/// Compiles `query` for `context` with the default options.
pub(crate) fn compile_default(handle: &Handle, query: &str, context: &str) -> CompileResult {
    compile(
        handle,
        query.as_bytes(),
        context.as_bytes(),
        &CompileOptions::default(),
    )
    .result
}

/// The compiled plan of `result`; fails the test otherwise.
pub(crate) fn plan(result: CompileResult) -> CompiledPlanDocument {
    match result {
        CompileResult::Plan(plan) => *plan,
        other @ CompileResult::Error(_) => panic!("expected a compiled plan, got {other:?}"),
        _ => panic!("unexpected variant"),
    }
}

/// The compile error of `result`; fails the test otherwise.
pub(crate) fn error(result: CompileResult) -> CompileErrorDocument {
    match result {
        CompileResult::Error(error) => error,
        other @ CompileResult::Plan(_) => panic!("expected a compile error, got {other:?}"),
        _ => panic!("unexpected variant"),
    }
}

/// The code of the first error of `result`.
pub(crate) fn first_code(result: CompileResult) -> String {
    error(result).errors[0].code.clone()
}
