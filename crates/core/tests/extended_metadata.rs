//! `display_name` and `extended_metadata` of the Apache Ossie development line are kept and never
//! affect compilation or any contract (OSS-5.4).
//!
//! The model is that of the `oss-cardinality-*` conformance cases, read at compile time.

#![cfg(test)]

mod support;

use menura_core::{
    CompiledPlanDocument, DescribeResult, DesiredDirection, Handle, LoadOptions,
    ModelDescriptionDocument, OssieFormat, describe, load,
};
use support::{analyst, compile_default, plan, query};

const MODEL: &str = include_str!("../../../conformance/models/oss-cardinality/model.yaml");

const CATALOG: &str =
    include_str!("../../../conformance/models/oss-cardinality/catalog-schema.json");

/// The field `region` and the dataset metric `visit_count` of [`MODEL`], each with a
/// `display_name` and every member of its `extended_metadata`.
fn with_metadata() -> String {
    MODEL
        .replacen(
            "      - name: region\n        expression: {sql: region}\n",
            "      - name: region\n        expression: {sql: region}\n        display_name: Sales region\n        \
             extended_metadata:\n          default_aggregation: count_distinct\n          \
             default_time_granularity: month\n          hidden: true\n          group_labels: [Geography]\n",
            1,
        )
        .replacen(
            "      - name: visit_count\n        expression: {sql: COUNT(*)}\n",
            "      - name: visit_count\n        expression: {sql: COUNT(*)}\n        display_name: Visits\n        \
             extended_metadata:\n          desired_direction: higher_is_better\n          hidden: false\n          \
             group_labels: [Traffic, Engagement]\n",
            1,
        )
}

fn loaded(model: &str) -> Handle {
    let options = LoadOptions {
        ossie_format: OssieFormat::Development,
        ..LoadOptions::default()
    };
    match load(model.as_bytes(), CATALOG.as_bytes(), None, &options) {
        Ok(handle) => handle,
        Err(error) => panic!("the model should load: {error:?}"),
    }
}

/// The plan of the visits by region, without the line and column of its warnings: the added
/// metadata moves the text of the model, not the JSON Pointer of a node.
fn visits_by_region(handle: &Handle) -> CompiledPlanDocument {
    let query = query(r#"{"dimensions": ["customers.region"], "metrics": ["visits.visit_count"]}"#);
    let mut plan = plan(compile_default(handle, &query, &analyst()));
    // The metadata adds lines to the model text, so a warning about a later node, here the
    // `W0E-02` of `customer_profile`, starts on a later line in the model with metadata. Line
    // and column locate the text, not the model; the code and JSON Pointer are still compared.
    for warning in &mut plan.warnings {
        if let Some(location) = warning.location.as_mut() {
            location.line = None;
            location.column = None;
        }
    }
    plan
}

#[test]
fn oss_5_4_display_name_and_extended_metadata_change_no_plan() {
    let model = with_metadata();
    assert_ne!(model, MODEL, "the metadata is added to the model");
    let without = loaded(MODEL);
    let with = loaded(&model);
    assert_eq!(
        with.warnings().count(),
        without.warnings().count(),
        "the metadata adds no warning"
    );
    assert_eq!(visits_by_region(&with), visits_by_region(&without));
}

/// The description of `handle` for the analyst.
fn description(handle: &Handle) -> ModelDescriptionDocument {
    match describe(handle, analyst().as_bytes()) {
        DescribeResult::Description(description) => *description,
        DescribeResult::Error(error) => panic!("the context should be admitted: {error:?}"),
    }
}

#[test]
fn dsc_3_14_describe_lists_the_declared_desired_direction_and_keeps_the_model_hash() {
    let with = description(&loaded(&with_metadata()));
    let without = description(&loaded(MODEL));
    let direction = |description: &ModelDescriptionDocument| {
        description
            .metrics
            .iter()
            .find(|metric| metric.reference == "VISITS.VISIT_COUNT")
            .map(|metric| metric.desired_direction)
    };
    assert_eq!(
        direction(&with),
        Some(Some(DesiredDirection::HigherIsBetter))
    );
    assert_eq!(direction(&without), Some(None), "it is never deduced");
    assert_eq!(
        with.model_hash, without.model_hash,
        "no hash covers it (OSS-5.4)"
    );
}

#[test]
fn oss_5_4_an_unknown_extended_metadata_value_rejects_the_model() {
    // OSS-5.4: the schema checks their form (OSS-5.1), so an unknown enumeration value, or a
    // member a metric's `extended_metadata` does not have, rejects the model with its E0B code.
    let options = LoadOptions {
        ossie_format: OssieFormat::Development,
        ..LoadOptions::default()
    };
    let unknown_value = with_metadata().replacen("count_distinct", "mode", 1);
    let metric_member = with_metadata().replacen(
        "desired_direction: higher_is_better",
        "default_time_granularity: month",
        1,
    );
    for model in [unknown_value, metric_member] {
        let Err(error) = load(model.as_bytes(), CATALOG.as_bytes(), None, &options) else {
            panic!("the model should be rejected");
        };
        assert!(error.errors[0].code.starts_with("E0B-"), "{error:?}");
    }
}
