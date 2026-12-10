//! The window extension through the whole load: WIN-2, WIN-3, WIN-8 and the codes `E0C-74` to
//! `E0C-78`.
//!
//! The model document and catalog schema of the `win-window` conformance model are read at
//! compile time; each test edits the model text to introduce the problems it needs.

use std::num::NonZeroU64;

use menura_contracts::types::audit_record::{LoadOptions, OssieFormat};
use menura_contracts::types::common::Grain;
use menura_model::internal_model::{
    Additivity, InternalModel, Metric, NormalizedName, WindowFrame,
};

use crate::stage::{LoadRejection, load_model};

const MODEL: &str = include_str!("../../../../../conformance/models/win-window/model.yaml");
const CATALOG: &str =
    include_str!("../../../../../conformance/models/win-window/catalog-schema.json");

/// The `window` of `billed_trailing` in [`MODEL`].
const TRAILING: &str = r#""window": {"base": "billed", "time_dimension": "invoices.invoice_date", "type": "trailing", "periods": 3, "grain": "month"}"#;

/// The text between the expression of a window metric of [`MODEL`] and the value of its
/// `base`.
const UP_TO_BASE: &str = "        custom_extensions:\n          - vendor_name: COMMON\n            data: '{\"namespace\": \"menura\", \"version\": 1, \"window\": {\"base\": \"";

/// The JSON Pointer of the `data` member of `billed_trailing` in [`MODEL`].
const TRAILING_DATA: &str = "/semantic_model/0/metrics/5/custom_extensions/0/data";

fn options() -> LoadOptions {
    LoadOptions {
        grant_authenticated_to_all: true,
        ossie_format: OssieFormat::Release,
        namespace: "menura".to_owned(),
        model_name: None,
        data_source: None,
    }
}

/// [`MODEL`] with the text `from`, written once in it, replaced by `to`.
fn with(from: &str, to: &str) -> String {
    assert_eq!(
        MODEL.matches(from).count(),
        1,
        "the model has `{from}` once"
    );
    MODEL.replacen(from, to, 1)
}

/// [`MODEL`] with the `window` of `billed_trailing` replaced by the JSON value `window`.
fn with_trailing(window: &str) -> String {
    with(TRAILING, &format!(r#""window": {window}"#))
}

fn loaded(model: &str) -> InternalModel {
    match load_model(model.as_bytes(), CATALOG.as_bytes(), &options()) {
        Ok(loaded) => loaded.model,
        Err(rejection) => panic!("the model loads, but: {rejection}"),
    }
}

fn rejection(model: &str) -> LoadRejection {
    match load_model(model.as_bytes(), CATALOG.as_bytes(), &options()) {
        Ok(_) => panic!("the model is rejected"),
        Err(rejection) => rejection,
    }
}

/// The code and JSON Pointer of every error that rejects `model`.
fn rejected(model: &str) -> Vec<(String, String)> {
    rejection(model)
        .errors
        .iter()
        .map(|diagnostic| {
            let pointer = diagnostic
                .location
                .as_ref()
                .map_or_else(String::new, |location| location.pointer.clone());
            (diagnostic.code.clone(), pointer)
        })
        .collect()
}

/// The codes that reject [`MODEL`] when the `window` of `billed_trailing` is `window`, each
/// located at its `data` member.
fn trailing_codes(window: &str) -> Vec<String> {
    rejected(&with_trailing(window))
        .into_iter()
        .map(|(code, pointer)| {
            assert_eq!(pointer, TRAILING_DATA);
            code
        })
        .collect()
}

fn metric<'model>(model: &'model InternalModel, name: &str) -> &'model Metric {
    model
        .parts()
        .metrics
        .iter()
        .find(|metric| metric.name.as_str() == name)
        .expect("a metric of the model")
}

#[test]
fn win_2_3_the_cumulative_and_trailing_windows_are_read() {
    let model = loaded(MODEL);
    let running = metric(&model, "BILLED_RUNNING");
    let window = running.window.as_ref().expect("a window metric");
    assert_eq!(window.base.as_str(), "BILLED");
    assert_eq!(window.time_dimension.dataset.as_str(), "INVOICES");
    assert_eq!(window.time_dimension.field.as_str(), "INVOICE_DATE");
    assert_eq!(window.frame, WindowFrame::Cumulative);
    assert!(running.context.is_none() && running.derived.is_none());
    let trailing = metric(&model, "BUYERS_TRAILING").window.as_ref();
    assert_eq!(
        trailing.map(|window| window.frame),
        Some(WindowFrame::Trailing {
            periods: NonZeroU64::new(90).expect("positive"),
            grain: Grain::Day,
        })
    );
}

#[test]
fn win_3_1_win_3_2_a_base_may_be_non_additive_or_derived() {
    let model = loaded(MODEL);
    assert!(model.parts().unusable.is_empty());
    for name in ["BUYERS_TRAILING", "AVERAGE_BILL_TRAILING"] {
        let found = metric(&model, name);
        assert!(found.query_errors.is_empty(), "{name} is usable");
        assert!(found.window.is_some(), "{name} is a window metric");
    }
}

#[test]
fn win_3_4_a_derived_metric_may_read_a_window_metric() {
    let model = loaded(MODEL);
    let derived = metric(&model, "BILLED_BEFORE_PERIOD");
    assert!(derived.query_errors.is_empty());
    let inputs = derived
        .derived
        .as_ref()
        .expect("a derived metric")
        .inputs
        .clone();
    let names: Vec<&str> = inputs.iter().map(NormalizedName::as_str).collect();
    assert_eq!(names, ["BILLED_RUNNING", "BILLED"]);
}

#[test]
fn win_8_1_4_type_and_classification_follow_the_base() {
    let model = loaded(MODEL);
    let base = metric(&model, "BILLED");
    let running = metric(&model, "BILLED_RUNNING");
    let typed = running.typed.as_ref().expect("a typed metric");
    assert_eq!(
        Some(&typed.value_type),
        base.typed.as_ref().map(|base| &base.value_type)
    );
    assert!(typed.nullable);
    let classification = running.classification.as_ref().expect("classified");
    let base_classification = base.classification.as_ref().expect("classified");
    assert!(classification.components.is_empty());
    assert_eq!(
        classification.home_datasets,
        base_classification.home_datasets
    );
    assert_eq!(classification.additivity, Additivity::NonAdditive);
    assert!(base_classification.recomposable);
    assert!(!classification.recomposable);
    let average = metric(&model, "AVERAGE_BILL_TRAILING").typed.as_ref();
    let derived = metric(&model, "AVERAGE_BILL").typed.as_ref();
    assert_eq!(
        average.map(|typed| &typed.value_type),
        derived.map(|typed| &typed.value_type)
    );
}

#[test]
fn win_8_1_1_periods_of_a_wrong_type_is_e0c_03() {
    for periods in [r#""3""#, "true", "null", "[3]"] {
        let window = format!(
            r#"{{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "trailing", "periods": {periods}, "grain": "month"}}"#
        );
        assert_eq!(trailing_codes(&window), ["E0C-03"], "periods {periods}");
    }
}

#[test]
fn win_2_4_win_8_1_1_a_number_that_is_not_a_positive_integer_is_e0c_76() {
    for periods in ["0", "-1", "2.5", "3.0"] {
        let window = format!(
            r#"{{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "trailing", "periods": {periods}, "grain": "month"}}"#
        );
        assert_eq!(trailing_codes(&window), ["E0C-76"], "periods {periods}");
    }
}

#[test]
fn win_8_1_1_missing_keys_and_values_outside_their_set_are_e0c_03() {
    let windows = [
        r#"{"time_dimension": "invoices.invoice_date", "type": "cumulative"}"#,
        r#"{"base": "billed", "type": "cumulative"}"#,
        r#"{"base": "billed", "time_dimension": "invoices.invoice_date"}"#,
        r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "trailing", "grain": "month"}"#,
        r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "trailing", "periods": 3}"#,
        r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "trailing", "periods": 3, "grain": "hour"}"#,
        r#"{"base": 1, "time_dimension": "invoices.invoice_date", "type": "cumulative"}"#,
        r#"{"base": "billed", "time_dimension": "invoice_date", "type": "cumulative"}"#,
        r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "running"}"#,
        "[]",
    ];
    for window in windows {
        assert_eq!(trailing_codes(window), ["E0C-03"], "{window}");
    }
}

#[test]
fn win_8_1_1_a_key_the_declared_type_does_not_list_is_e0c_02() {
    let window = r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "cumulative", "periods": 3, "grain": "month"}"#;
    assert_eq!(trailing_codes(window), ["E0C-02"]);
    let window = r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "type": "trailing", "periods": 3, "grain": "month", "offset": 1}"#;
    assert_eq!(trailing_codes(window), ["E0C-02"]);
}

#[test]
fn win_8_1_1_without_a_valid_type_only_undefined_keys_are_e0c_02() {
    let window = r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "periods": 3, "grain": "month"}"#;
    assert_eq!(trailing_codes(window), ["E0C-03"]);
    let window = r#"{"base": "billed", "time_dimension": "invoices.invoice_date", "type": 7, "periods": 3, "size": 2}"#;
    assert_eq!(trailing_codes(window), ["E0C-02", "E0C-03"]);
}

#[test]
fn win_8_1_1_a_window_metric_with_additivity_is_e0c_36() {
    let window = format!(
        r#"{}, "additivity": {{"type": "non_additive"}}"#,
        &TRAILING[10..]
    );
    let model = with(TRAILING, &format!(r#""window": {window}"#));
    assert_eq!(
        rejected(&model),
        [("E0C-36".to_owned(), TRAILING_DATA.to_owned())]
    );
}

#[test]
fn win_8_e0c_74_a_base_that_names_no_metric_or_another_expression() {
    let model = with_trailing(
        r#"{"base": "billing", "time_dimension": "invoices.invoice_date", "type": "cumulative"}"#,
    );
    assert_eq!(
        rejected(&model),
        [("E0C-74".to_owned(), TRAILING_DATA.to_owned())]
    );
    let model = with_trailing(
        r#"{"base": "invoice_count", "time_dimension": "invoices.invoice_date", "type": "cumulative"}"#,
    );
    assert_eq!(
        rejected(&model),
        [("E0C-74".to_owned(), TRAILING_DATA.to_owned())]
    );
}

#[test]
fn win_8_e0c_74_a_window_metric_also_derived_or_context_is_never_e0c_60() {
    let both = format!(
        r#"{TRAILING}, "context": {{"base": "invoice_count", "modifier": {{"type": "share_of_total", "remove": "all"}}}}"#
    );
    assert_eq!(
        rejected(&with(TRAILING, &both)),
        [("E0C-74".to_owned(), TRAILING_DATA.to_owned())]
    );
    let both = format!(r#"{TRAILING}, "derived": {{}}"#);
    assert_eq!(
        rejected(&with(TRAILING, &both)),
        [("E0C-74".to_owned(), TRAILING_DATA.to_owned())]
    );
}

#[test]
fn win_3_4_e0c_77_a_base_that_is_or_reads_a_window_metric() {
    for base in ["billed_running", "billed_before_period"] {
        let window = format!(
            r#"{{"base": "{base}", "time_dimension": "invoices.invoice_date", "type": "cumulative"}}"#
        );
        let from = format!("expression: 'AGG(billed)'}}]}}\n{UP_TO_BASE}{base}\"");
        let to = format!("expression: 'AGG({base})'}}]}}\n{UP_TO_BASE}{base}\"");
        let model = with_trailing(&window).replacen(&from, &to, 1);
        assert_eq!(trailing_errors(&model), ["E0C-77"], "{base}");
    }
}

#[test]
fn win_2_2_e0c_75_a_time_dimension_that_is_missing_or_not_a_time_field() {
    for time in ["invoices.paid_date", "customers.region", "invoices.billed"] {
        let window =
            format!(r#"{{"base": "billed", "time_dimension": "{time}", "type": "cumulative"}}"#);
        assert_eq!(trailing_codes(&window), ["E0C-75"], "{time}");
    }
}

/// The codes of the errors that reject `model`, which must all be located at the `data`
/// member of `billed_trailing`.
fn trailing_errors(model: &str) -> Vec<String> {
    rejected(model)
        .into_iter()
        .map(|(code, pointer)| {
            assert_eq!(pointer, TRAILING_DATA);
            code
        })
        .collect()
}
