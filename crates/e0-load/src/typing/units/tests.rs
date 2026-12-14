//! `E0C-85` in E0.f: BIZ-3.3, BIZ-6.1.3 and BIZ-6.1.4, through the stage function.
//!
//! The models of the `biz-3-3-*` and `biz-6-1-3-*` conformance cases are read at compile time.

use menura_contracts::types::audit_record::{LoadOptions, OssieFormat};
use menura_contracts::types::compiled_plan::Diagnostic;

use crate::stage::{LoadRejection, LoadedModel, load_model};

const CATALOG: &str =
    include_str!("../../../../../conformance/models/sid-biz-full/catalog-schema.json");
const FULL: &str = include_str!("../../../../../conformance/models/sid-biz-full/model.yaml");
const TEXT_FIELD: &str =
    include_str!("../../../../../conformance/models/biz-3-3-text-field-001/model.yaml");
const TEXT_METRIC: &str =
    include_str!("../../../../../conformance/models/biz-3-3-text-metric-001/model.yaml");
const UNUSABLE_LATER: &str =
    include_str!("../../../../../conformance/models/biz-3-3-unusable-later-001/model.yaml");
const UNUSABLE_LATER_CATALOG: &str = include_str!(
    "../../../../../conformance/models/biz-3-3-unusable-later-001/catalog-schema.json"
);
const UNTYPED: &str =
    include_str!("../../../../../conformance/models/biz-3-3-untyped-001/model.yaml");
const EXTENSIONS_FAILED: &str =
    include_str!("../../../../../conformance/models/biz-6-1-3-extensions-failed-001/model.yaml");
const DEVELOPMENT: &str =
    include_str!("../../../../../conformance/models/sid-biz-development/model.yaml");

const REGION_DATA: &str = "/semantic_model/0/datasets/1/fields/2/custom_extensions/0/data";

fn options(ossie_format: OssieFormat) -> LoadOptions {
    LoadOptions {
        grant_authenticated_to_all: false,
        ossie_format,
        namespace: "menura".to_owned(),
        model_name: None,
        data_source: None,
    }
}

fn load(model: &str) -> Result<LoadedModel, LoadRejection> {
    load_model(
        model.as_bytes(),
        CATALOG.as_bytes(),
        &options(OssieFormat::Release),
    )
}

fn rejected(model: &str) -> LoadRejection {
    match load(model) {
        Ok(_) => panic!("the model is rejected"),
        Err(rejection) => rejection,
    }
}

fn located(diagnostics: &[Diagnostic]) -> Vec<(&str, &str)> {
    diagnostics
        .iter()
        .map(|diagnostic| {
            let pointer = diagnostic
                .location
                .as_ref()
                .map_or("", |location| location.pointer.as_str());
            (diagnostic.code.as_str(), pointer)
        })
        .collect()
}

fn codes(diagnostics: &[Diagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect()
}

#[test]
fn biz_3_3_a_unit_on_numeric_elements_is_accepted() {
    let loaded = load(FULL).expect("the model loads");
    assert!(loaded.warnings.is_empty());
    let development = load_model(
        DEVELOPMENT.as_bytes(),
        CATALOG.as_bytes(),
        &options(OssieFormat::Development),
    )
    .expect("the development model loads");
    assert!(development.warnings.is_empty());
}

#[test]
fn biz_3_3_a_unit_on_a_text_field_is_e0c_85() {
    let rejection = rejected(TEXT_FIELD);
    assert_eq!(located(&rejection.errors), [("E0C-85", REGION_DATA)]);
}

#[test]
fn biz_3_3_a_unit_on_a_text_metric_is_e0c_85() {
    let rejection = rejected(TEXT_METRIC);
    assert_eq!(
        located(&rejection.errors),
        [(
            "E0C-85",
            "/semantic_model/0/metrics/2/custom_extensions/0/data"
        )]
    );
}

#[test]
fn biz_3_3_a_typed_field_is_checked_even_if_a_later_substage_makes_it_unusable() {
    let Err(rejection) = load_model(
        UNUSABLE_LATER.as_bytes(),
        UNUSABLE_LATER_CATALOG.as_bytes(),
        &options(OssieFormat::Release),
    ) else {
        panic!("the model is rejected");
    };
    assert_eq!(located(&rejection.errors), [("E0C-85", REGION_DATA)]);
    assert_eq!(codes(&rejection.warnings), ["W0F-01"]);
}

#[test]
fn biz_3_3_a_field_without_a_type_is_not_checked() {
    let loaded = load(UNTYPED).expect("the model loads");
    assert_eq!(codes(&loaded.warnings), ["W0F-01"]);
}

#[test]
fn biz_6_1_3_the_unit_is_not_checked_when_e0c_fails() {
    let rejection = rejected(EXTENSIONS_FAILED);
    assert_eq!(
        located(&rejection.errors),
        [(
            "E0C-02",
            "/semantic_model/0/datasets/0/custom_extensions/0/data"
        )]
    );
}

#[test]
fn biz_6_1_4_a_deprecated_certification_adds_no_warning() {
    assert!(FULL.contains(r#""certification": {"status": "deprecated"}"#));
    let loaded = load(FULL).expect("the model loads");
    assert!(loaded.warnings.is_empty());
    assert!(loaded.model.parts().unusable.is_empty());
}
