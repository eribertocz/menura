//! The load rules of the Apache Ossie tracked commit `4d70c2a`, through `load` and `compile`:
//! the names of a key (E0D-3.1, DEV-2, OSS-5.1, `E0D-01`, `W0D-02`), `AGG(…)` in a dataset
//! metric of the development line (E0F-2.2, section 4.5) and a call to `METRIC` (E0F-2.6).
//!
//! The models are those of the conformance cases that cover these rules, read at compile time.

#![cfg(test)]

mod support;

use menura_core::{CompileErrorDocument, Handle, InputDocument, LoadOptions, OssieFormat, load};
use support::{compile_default, context, error, first_code, plan, query};

macro_rules! conformance_model {
    ($name:literal) => {
        (
            include_str!(concat!(
                "../../../conformance/models/",
                $name,
                "/model.yaml"
            )),
            include_str!(concat!(
                "../../../conformance/models/",
                $name,
                "/catalog-schema.json"
            )),
        )
    };
}

fn development() -> LoadOptions {
    let mut options = LoadOptions::default();
    options.ossie_format = OssieFormat::Development;
    options
}

fn loaded((model, catalog): (&str, &str), options: &LoadOptions) -> Handle {
    match load(model.as_bytes(), catalog.as_bytes(), None, options) {
        Ok(handle) => handle,
        Err(error) => panic!("the model should load: {error:?}"),
    }
}

fn rejected((model, catalog): (&str, &str), options: &LoadOptions) -> CompileErrorDocument {
    match load(model.as_bytes(), catalog.as_bytes(), None, options) {
        Ok(_) => panic!("the model should be rejected"),
        Err(error) => error,
    }
}

fn warning_codes(handle: &Handle) -> Vec<String> {
    handle
        .warnings()
        .map(|warning| warning.code.clone())
        .collect()
}

/// The first error of `error` as its code and the pointer of its model location.
fn first_error(error: &CompileErrorDocument) -> (String, String) {
    let first = &error.errors[0];
    let location = first.location.as_ref().expect("the error is located");
    assert_eq!(location.document, InputDocument::Model);
    (first.code.clone(), location.pointer.clone())
}

fn analyst() -> String {
    context("sample-analyst", &["analyst"], "{}")
}

fn metric_query(metric: &str) -> String {
    query(&format!(
        r#"{{"dimensions": ["orders.status"], "metrics": ["{metric}"]}}"#
    ))
}

#[test]
fn e0d_3_1_dev_2_a_key_that_names_a_field_twice_rejects_the_model() {
    let error = rejected(
        conformance_model!("e0-references-key-names-a-field-twice-001"),
        &LoadOptions::default(),
    );
    assert_eq!(
        first_error(&error),
        (
            "E0D-01".to_owned(),
            "/semantic_model/0/datasets/0/primary_key/1".to_owned()
        )
    );
    assert_eq!(error.errors.len(), 1);
}

#[test]
fn e0d_3_1_oss_5_1_a_development_key_that_names_a_field_twice_is_e0d_01_not_e0b() {
    let error = rejected(
        conformance_model!("e0-references-development-key-names-a-field-twice-001"),
        &development(),
    );
    assert_eq!(
        first_error(&error),
        ("E0D-01".to_owned(), "/datasets/0/primary_key/1".to_owned())
    );
    assert!(
        error
            .errors
            .iter()
            .all(|diagnostic| !diagnostic.code.starts_with("E0B")),
        "{error:?}"
    );
}

#[test]
fn e0d_3_1_w0d_02_a_restated_unique_key_warns_and_the_model_is_valid() {
    let handle = loaded(
        conformance_model!("e0-references-restated-key"),
        &LoadOptions::default(),
    );
    assert_eq!(warning_codes(&handle), ["W0D-02", "W0D-02"]);
    let pointers: Vec<String> = handle
        .warnings()
        .map(|warning| {
            warning
                .location
                .as_ref()
                .expect("the warning is located")
                .pointer
                .clone()
        })
        .collect();
    assert_eq!(
        pointers,
        [
            "/semantic_model/0/datasets/0/unique_keys/1",
            "/semantic_model/0/datasets/0/unique_keys/2"
        ]
    );
    plan(compile_default(
        &handle,
        &metric_query("total_amount"),
        &analyst(),
    ));
}

#[test]
fn e0f_2_2_agg_in_a_development_dataset_metric_is_e0f_02() {
    let handle = loaded(
        conformance_model!("e0-development-agg-in-dataset-metric"),
        &development(),
    );
    assert_eq!(
        warning_codes(&handle),
        ["W0F-01", "W0F-01", "W0F-01", "W0F-01"]
    );
    for metric in [
        "orders.agg_of_field",
        "orders.agg_of_source_column",
        "orders.agg_of_dataset_metric",
        "orders.agg_of_aggregate",
    ] {
        assert_eq!(
            first_code(compile_default(&handle, &metric_query(metric), &analyst())),
            "E0F-02",
            "{metric}"
        );
    }
    plan(compile_default(
        &handle,
        &metric_query("orders.amount_sum"),
        &analyst(),
    ));
}

#[test]
fn e0f_2_6_a_call_to_metric_is_e0f_02_and_the_name_metric_stays_valid() {
    let handle = loaded(
        conformance_model!("e0-metric-call"),
        &LoadOptions::default(),
    );
    assert_eq!(warning_codes(&handle), ["W0F-01", "W0F-01"]);
    for metric in ["metric_call", "lower_case_metric_call"] {
        let error = error(compile_default(&handle, &metric_query(metric), &analyst()));
        assert_eq!(error.errors[0].code, "E0F-02", "{metric}");
    }
    plan(compile_default(
        &handle,
        &metric_query("metric"),
        &analyst(),
    ));
}

#[test]
fn e0d_3_1_an_entry_rejected_with_e0d_01_reports_no_w0d_02() {
    let error = rejected(
        conformance_model!("e0-references-key-names-a-field-twice-002"),
        &LoadOptions::default(),
    );
    assert_eq!(
        first_error(&error),
        (
            "E0D-01".to_owned(),
            "/semantic_model/0/datasets/0/unique_keys/0/1".to_owned()
        )
    );
    assert_eq!(error.errors.len(), 1);
    assert!(
        error
            .warnings
            .iter()
            .all(|warning| warning.code != "W0D-02"),
        "{error:?}"
    );
}

#[test]
fn e0f_2_6_e0f_2_4_a_call_to_metric_with_over_is_a_windowed_metric() {
    let handle = loaded(
        conformance_model!("e0-metric-call-windowed"),
        &LoadOptions::default(),
    );
    assert_eq!(warning_codes(&handle), ["W0F-01"]);
    assert_eq!(
        first_code(compile_default(
            &handle,
            &metric_query("windowed_metric_call"),
            &analyst()
        )),
        "E_DEFERRED_WINDOWED_METRIC"
    );
}
