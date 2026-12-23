//! CON-6.2: every deprecation warning carries `removal`, the Menura version that removes the
//! deprecated form, `2.0.0` for every deprecation of Menura 1.x; no other warning carries it.
//! The conformance case format names warnings by code only, so these tests check the member on
//! the compiled plans of the conformance models that report each warning.

#![cfg(test)]

mod support;

use menura_contracts::{ContractKind, REMOVAL_IN_MENURA_2, validate_structure};
use menura_core::{CompiledPlanDocument, Diagnostic, Handle, LoadOptions, load, plan_json};
use support::{CATALOG_SCHEMA, MODEL, analyst, compile_default, plan};

const FORMER_NAMESPACE_MODEL: &str =
    include_str!("../../../conformance/models/e0-extensions-former-namespace-001/model.yaml");
const FORMER_NAMESPACE_SCHEMA: &str = include_str!(
    "../../../conformance/models/e0-extensions-former-namespace-001/catalog-schema.json"
);
const FORMER_NAMESPACE_CONTEXT: &str = include_str!(
    "../../../conformance/models/e0-extensions-former-namespace-001/contexts/analyst.json"
);
const FORMER_SCHEMA_MODEL: &str =
    include_str!("../../../conformance/models/cat-schema-former-name-001/model.yaml");
const FORMER_SCHEMA_SCHEMA: &str =
    include_str!("../../../conformance/models/cat-schema-former-name-001/catalog-schema.json");
const FORMER_SCHEMA_CONTEXT: &str =
    include_str!("../../../conformance/models/cat-schema-former-name-001/contexts/analyst.json");
const SAMPLE_MODEL: &str = include_str!("../../../conformance/models/sample/model.yaml");
const SAMPLE_CATALOG: &str = include_str!("../../../conformance/models/sample/catalog-schema.json");

/// The query of `total_amount` by `orders.status` of the former-name conformance models.
const STATUS_QUERY: &str = r#"{"contract": "menura.query", "contract_version": "1.1.0",
    "time_zone": "UTC", "query": {"dimensions": ["orders.status"],
    "metrics": [{"metric": "total_amount", "alias": "total_amount"}]}}"#;

fn handle(model: &str, catalog_schema: &str) -> Handle {
    load(
        model.as_bytes(),
        catalog_schema.as_bytes(),
        None,
        &LoadOptions::default(),
    )
    .unwrap()
}

fn compiled(handle: &Handle, query: &str, context: &str) -> CompiledPlanDocument {
    let document = plan(compile_default(handle, query, context));
    let text = plan_json(&document).unwrap();
    validate_structure(
        ContractKind::CompiledPlan,
        &serde_json::from_str(&text).unwrap(),
    )
    .unwrap();
    document
}

/// The `removal` member of a diagnostic as the documents write it.
fn written_removal(diagnostic: &Diagnostic) -> Option<String> {
    let value = serde_json::to_value(diagnostic).unwrap();
    value
        .get("removal")
        .map(|removal| removal.as_str().unwrap().to_owned())
}

fn warning<'plan>(document: &'plan CompiledPlanDocument, code: &str) -> &'plan Diagnostic {
    document
        .warnings
        .iter()
        .find(|warning| warning.code == code)
        .unwrap()
}

#[test]
fn con_6_2_deprecation_removal_001_a_query_with_the_former_contract_name() {
    let query = support::amount_by_region().replace("menura.query", "semantic_compiler.query");
    let document = compiled(&handle(MODEL, CATALOG_SCHEMA), &query, &analyst());
    let warning = warning(&document, "WQRY-01");
    assert_eq!(warning.location.as_ref().unwrap().pointer, "/contract");
    assert_eq!(warning.removal(), Some(REMOVAL_IN_MENURA_2));
    assert_eq!(written_removal(warning).as_deref(), Some("2.0.0"));
    let text = plan_json(&document).unwrap();
    assert!(text.contains(r#""removal": "2.0.0""#), "{text}");
}

#[test]
fn con_6_2_deprecation_removal_002_a_model_entry_under_the_former_namespace() {
    let handle = handle(FORMER_NAMESPACE_MODEL, FORMER_NAMESPACE_SCHEMA);
    let document = compiled(&handle, STATUS_QUERY, FORMER_NAMESPACE_CONTEXT);
    let warning = warning(&document, "W0C-02");
    assert_eq!(warning.removal(), Some(REMOVAL_IN_MENURA_2));
    assert_eq!(written_removal(warning).as_deref(), Some("2.0.0"));
}

#[test]
fn con_6_2_deprecation_removal_003_a_catalog_schema_with_the_former_contract_name() {
    let handle = handle(FORMER_SCHEMA_MODEL, FORMER_SCHEMA_SCHEMA);
    let document = compiled(&handle, STATUS_QUERY, FORMER_SCHEMA_CONTEXT);
    let warning = warning(&document, "WCAT-05");
    assert_eq!(warning.removal(), Some(REMOVAL_IN_MENURA_2));
    assert_eq!(written_removal(warning).as_deref(), Some("2.0.0"));
}

#[test]
fn con_6_2_deprecation_removal_004_a_warning_that_is_not_a_deprecation_has_no_removal() {
    let model = SAMPLE_MODEL.replacen(
        "          - name: amount\n",
        "          - name: discount\n            expression: {dialects: [{dialect: ANSI_SQL, expression: discount}]}\n          - name: amount\n",
        1,
    );
    let handle = handle(&model, SAMPLE_CATALOG);
    let warnings: Vec<&Diagnostic> = handle.warnings().collect();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].code, "W0D-01");
    assert_eq!(warnings[0].removal(), None);
    assert_eq!(written_removal(warnings[0]), None);
}
