//! Stable ids and business metadata change no compilation result and no contract other than
//! the model hash (SID-1.1, SID-3.4, SID-4.3, BIZ-1.1, BIZ-4.4, BIZ-5.1, BIZ-5.2).
//!
//! `sid-biz-full` declares an id on every element and business metadata on every dataset,
//! field and metric; `sid-biz-plain` is the same document without them, every other node at
//! the same line and column. Both are read at compile time from the conformance models.

#![cfg(test)]

mod internal_model;
mod support;

use internal_model::{internal_model, model_hash};
use menura_core::{
    Compilation, CompileOptions, CompileResult, Dialect, Handle, LoadOptions, compile,
    dependencies, explain, integrity_checks, migrate,
};
use support::{context, handle_with, query};

const WITH: &str = include_str!("../../../conformance/models/sid-biz-full/model.yaml");
const WITHOUT: &str = include_str!("../../../conformance/models/sid-biz-plain/model.yaml");
const CATALOG: &str = include_str!("../../../conformance/models/sid-biz-full/catalog-schema.json");

/// The queries compiled on both models: plans under a row policy and through a join, and a
/// compile error.
const QUERIES: [&str; 4] = [
    r#"{"dimensions": ["orders.region"], "metrics": ["total_amount"]}"#,
    r#"{"dimensions": ["customers.region"], "metrics": ["order_count", "total_amount"]}"#,
    r#"{"dimensions": ["customers.name"], "metrics": ["order_count"]}"#,
    r#"{"dimensions": ["orders.region"], "metrics": ["revenue"]}"#,
];

fn handles() -> (Handle, Handle) {
    let options = LoadOptions::default();
    (
        handle_with(WITH, CATALOG, None, &options),
        handle_with(WITHOUT, CATALOG, None, &options),
    )
}

fn analyst() -> String {
    context("analyst-1", &["analyst"], "{}")
}

fn audited() -> CompileOptions {
    let mut options = CompileOptions::default();
    options.audit = true;
    options
}

/// The compilation of the wide-table query `text` on `handle`, with its audit record.
fn compiled(handle: &Handle, text: &str) -> Compilation {
    compile(
        handle,
        query(text).as_bytes(),
        analyst().as_bytes(),
        &audited(),
    )
}

#[test]
fn sid_1_1_an_id_changes_no_compilation_result() {
    let (with, without) = handles();
    assert_ne!(model_hash(&with), model_hash(&without));
    let mut plans = 0;
    for (index, text) in QUERIES.iter().enumerate() {
        let (found, expected) = (compiled(&with, text), compiled(&without, text));
        if matches!(expected.result, CompileResult::Plan(_)) {
            plans += 1;
        }
        assert_eq!(found.result, expected.result, "query {index}");
        let (Some(mut found_audit), Some(expected_audit)) = (found.audit, expected.audit) else {
            panic!("every compilation has an audit record");
        };
        assert_eq!(found_audit.inputs.model, model_hash(&with));
        assert_eq!(expected_audit.inputs.model, model_hash(&without));
        found_audit.inputs.model = expected_audit.inputs.model.clone();
        assert_eq!(found_audit, expected_audit, "query {index}");
        let explained = |handle: &Handle| {
            explain(
                handle,
                query(text).as_bytes(),
                analyst().as_bytes(),
                &CompileOptions::default(),
            )
        };
        assert_eq!(explained(&with), explained(&without), "query {index}");
    }
    assert_eq!(
        plans, 3,
        "three queries compile to a plan, one to a compile error"
    );
}

#[test]
fn biz_1_1_business_metadata_changes_no_integrity_check() {
    let (with, without) = handles();
    let mut found = integrity_checks(&with, Dialect::Duckdb).expect("the checks are generated");
    let expected = integrity_checks(&without, Dialect::Duckdb).expect("the checks are generated");
    assert!(!expected.checks.is_empty());
    assert_ne!(found.model_hash, expected.model_hash);
    found.model_hash = expected.model_hash.clone();
    assert_eq!(found, expected);
}

#[test]
fn sid_4_3_no_id_appears_in_any_output() {
    let (with, _) = handles();
    let mut texts = Vec::new();
    for text in QUERIES {
        let compilation = compiled(&with, text);
        texts.push(match &compilation.result {
            CompileResult::Plan(plan) => serde_json::to_string(plan),
            CompileResult::Error(error) => serde_json::to_string(error),
            _ => panic!("unexpected variant"),
        });
        texts.push(serde_json::to_string(&compilation.audit));
    }
    texts.push(serde_json::to_string(
        &integrity_checks(&with, Dialect::Duckdb).expect("the checks are generated"),
    ));
    for text in texts {
        let text = text.expect("the output serializes");
        for declared in [
            "ds-orders",
            "pol-region",
            "met-total-amount",
            "Finance analytics",
            "EUR",
        ] {
            assert!(!text.contains(declared), "`{declared}` appears in {text}");
        }
    }
}

#[test]
fn sid_4_3_the_migration_report_lists_the_same_changes() {
    let former = |model: &str| {
        model.replace(
            r#""namespace": "menura""#,
            r#""namespace": "semantic_compiler""#,
        )
    };
    let options = LoadOptions::default();
    let found = migrate(former(WITH).as_bytes(), &options).expect("the model is migrated");
    let expected = migrate(former(WITHOUT).as_bytes(), &options).expect("the model is migrated");
    assert!(!expected.changes.is_empty());
    assert_eq!(found.changes, expected.changes);
    assert_eq!(found.producer, expected.producer);
    assert_eq!(found.contract_version, expected.contract_version);
}

/// The `object` and `definition_hash` of every entry of the model-dependency document of
/// `handle`.
fn definition_hashes(handle: &Handle) -> Vec<(String, String)> {
    let document = dependencies(handle).expect("the dependencies are computed");
    let value = serde_json::to_value(&document).expect("the document serializes");
    let mut hashes = Vec::new();
    for kind in ["datasets", "relationships", "fields", "metrics", "policies"] {
        for entry in value[kind].as_array().into_iter().flatten() {
            let member = |name: &str| entry[name].as_str().unwrap_or_default().to_owned();
            hashes.push((member("object"), member("definition_hash")));
        }
    }
    hashes
}

#[test]
fn sid_3_4_an_id_is_outside_every_definition_hash() {
    let (with, without) = handles();
    let hashes = definition_hashes(&with);
    assert!(
        hashes
            .iter()
            .any(|(object, _)| object == "policy:ORDERS.REGION_SCOPE")
    );
    assert_eq!(hashes, definition_hashes(&without));
}

#[test]
fn biz_5_2_business_metadata_is_outside_every_definition_hash() {
    let (with, without) = handles();
    assert_eq!(definition_hashes(&with), definition_hashes(&without));
    let summary_hashes = |model: &str| -> Vec<String> {
        internal_model(model.as_bytes(), CATALOG.as_bytes())
            .parts()
            .summaries
            .iter()
            .map(|summary| summary.definition_hash.to_string())
            .collect()
    };
    assert_eq!(summary_hashes(WITH), summary_hashes(WITHOUT));
}

#[test]
fn biz_5_1_business_metadata_is_in_the_model_hash() {
    let (with, without) = handles();
    assert_ne!(model_hash(&with), model_hash(&without));
    let only_ids = WITH
        .split('\n')
        .map(|line| match line.find(r#", "business": "#) {
            Some(start) => format!("{}}}'", &line[..start]),
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!only_ids.contains(r#""business""#));
    let ids = handle_with(&only_ids, CATALOG, None, &LoadOptions::default());
    assert_ne!(model_hash(&ids), model_hash(&with));
    assert_ne!(model_hash(&ids), model_hash(&without));
}
