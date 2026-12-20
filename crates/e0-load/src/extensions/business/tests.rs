//! The business-metadata extension in E0.c: BIZ-1.2, BIZ-2, BIZ-3.6, BIZ-3.7, BIZ-6.1.1 and
//! BIZ-6.1.2.
//!
//! The model document of the `biz-*` conformance cases that accept it is read here at compile
//! time; each test edits the `business` of the metric `total_amount`.

use menura_contracts::types::audit_record::OssieFormat;

use crate::extensions::output::{Extensions, ExtensionsFailure};
use crate::extensions::{DEFAULT_NAMESPACE, validate_extensions};
use crate::read::read_document;
use crate::structure::validate_structure;

const FULL: &str = include_str!("../../../../../conformance/models/sid-biz-full/model.yaml");

const ORDERS_DATA: &str = "/semantic_model/0/datasets/1/custom_extensions/0/data";
const TOTAL_AMOUNT_DATA: &str = "/semantic_model/0/metrics/0/custom_extensions/0/data";

/// The `data` of the metric `total_amount` in [`FULL`].
const TOTAL_AMOUNT: &str = r#"data: '{"namespace": "menura", "version": 1, "id": "met-total-amount", "business": {"unit": {"currency": "EUR"}, "owner": "Finance analytics", "certification": {"status": "certified", "date": "2026-11-02"}, "translations": {"de-DE": {"display_name": "Umsatz", "description": "Fakturierter Nettoumsatz", "synonyms": ["Erlös", "Erlöse"]}, "fr": {"display_name": "Chiffre d''affaires"}, "en-GB": {"synonyms": ["revenue"]}}}}'"#;

fn validate(model: &str) -> Result<Extensions, ExtensionsFailure> {
    let document = read_document(model.as_bytes()).expect("the document is read");
    let structure =
        validate_structure(&document, OssieFormat::Release, None).expect("the structure is valid");
    validate_extensions(&document, &structure.semantic_model, DEFAULT_NAMESPACE)
}

/// [`FULL`] where the metric `total_amount` has the `business` value `business`, a JSON text.
fn with_business(business: &str) -> String {
    assert!(
        FULL.contains(TOTAL_AMOUNT),
        "the model has the metric entry"
    );
    FULL.replacen(
        TOTAL_AMOUNT,
        &format!(r#"data: '{{"namespace": "menura", "version": 1, "business": {business}}}'"#),
        1,
    )
}

/// The code and message of every rejecting diagnostic of `model`, each at the `data` member
/// of `total_amount`.
fn rejected(model: &str) -> Vec<(&'static str, String)> {
    validate(model)
        .expect_err("the extensions are rejected")
        .errors
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.pointer.as_str(), TOTAL_AMOUNT_DATA);
            (diagnostic.code.as_str(), diagnostic.message.clone())
        })
        .collect()
}

fn codes(business: &str) -> Vec<&'static str> {
    rejected(&with_business(business))
        .into_iter()
        .map(|(code, _)| code)
        .collect()
}

#[test]
fn biz_2_every_key_on_every_allowed_element_is_accepted() {
    let extensions = validate(FULL).expect("the model is accepted");
    assert!(extensions.warnings.is_empty());
}

#[test]
fn biz_3_7_translated_synonyms_may_repeat_the_base_synonyms() {
    assert!(FULL.contains("ai_context: {synonyms: [revenue]}"));
    assert!(FULL.contains(r#""en-GB": {"synonyms": ["revenue"]}"#));
    validate(FULL).expect("a translated synonym equal to a base synonym is accepted");
}

#[test]
fn biz_1_2_base_language_keys_are_unknown() {
    for key in ["display_name", "description", "synonyms", "label"] {
        assert_eq!(
            codes(&format!(r#"{{"{key}": "Revenue"}}"#)),
            ["E0C-02"],
            "{key}"
        );
    }
}

#[test]
fn biz_6_1_1_a_unit_on_a_dataset_is_an_unknown_key() {
    let model = FULL.replacen(
        r#""business": {"owner": "Finance analytics", "certification": {"status": "deprecated"}"#,
        r#""business": {"unit": {"currency": "EUR"}, "owner": "Finance analytics", "certification": {"status": "deprecated"}"#,
        1,
    );
    let errors = validate(&model).expect_err("the unit is rejected").errors;
    let found: Vec<(&str, &str)> = errors
        .iter()
        .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.pointer.as_str()))
        .collect();
    assert_eq!(found, [("E0C-02", ORDERS_DATA)]);
}

#[test]
fn biz_6_1_1_each_wrong_shape_is_e0c_03() {
    for business in [
        r#""finance""#,
        "{}",
        r#"{"owner": ""}"#,
        r#"{"owner": 3}"#,
        r#"{"unit": {}}"#,
        r#"{"unit": {"currency": "EUR", "ucum": "kg"}}"#,
        r#"{"unit": {"currency": 978}}"#,
        r#"{"unit": "EUR"}"#,
        r#"{"certification": {"date": "2026-11-02"}}"#,
        r#"{"certification": {"status": "approved"}}"#,
        r#"{"certification": {"status": "draft", "authority": ""}}"#,
        r#"{"certification": {"status": "draft", "date": ""}}"#,
        r#"{"certification": {"status": "draft", "date": 20261102}}"#,
        r#"{"translations": {}}"#,
        r#"{"translations": []}"#,
        r#"{"translations": {"de": {}}}"#,
        r#"{"translations": {"de": {"display_name": ""}}}"#,
        r#"{"translations": {"de": {"description": 1}}}"#,
        r#"{"translations": {"de": {"synonyms": []}}}"#,
        r#"{"translations": {"de": {"synonyms": "Umsatz"}}}"#,
        r#"{"translations": {"de": {"synonyms": ["Umsatz", 1]}}}"#,
        r#"{"translations": {"de": {"synonyms": ["Umsatz", ""]}}}"#,
        r#"{"unit": {"currency": ""}}"#,
        r#"{"unit": {"ucum": ""}}"#,
    ] {
        assert_eq!(codes(business), ["E0C-03"], "{business}");
    }
}

#[test]
fn biz_6_1_1_unknown_keys_are_e0c_02() {
    for business in [
        r#"{"steward": "Finance"}"#,
        r#"{"unit": {"currency_code": "EUR"}}"#,
        r#"{"certification": {"status": "draft", "by": "board"}}"#,
        r#"{"translations": {"de": {"label": "Umsatz"}}}"#,
    ] {
        assert_eq!(codes(business), ["E0C-02"], "{business}");
    }
}

#[test]
fn biz_6_1_2_value_codes_are_ordered_by_code() {
    let business = r#"{"translations": {"EN": {"synonyms": ["a", "a"]}}, "certification": {"status": "draft", "date": "2026-02-30"}, "unit": {"currency": "eur"}}"#;
    assert_eq!(codes(business), ["E0C-81", "E0C-82", "E0C-83", "E0C-84"]);
}

#[test]
fn biz_6_1_2_each_offending_value_is_reported_once() {
    let business = r#"{"translations": {"EN": {"synonyms": ["a", "b", "a", "a", "b"]}, "FR": {"display_name": "x"}, "de": {"synonyms": ["c", "c"]}}}"#;
    let found = rejected(&with_business(business));
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|(code, message)| (*code, message.as_str()))
        .collect();
    assert_eq!(found.len(), 5, "{found:?}");
    assert_eq!(found[0].0, "E0C-83");
    assert!(found[0].1.contains(r#""EN""#), "{}", found[0].1);
    assert_eq!(found[1].0, "E0C-83");
    assert!(found[1].1.contains(r#""FR""#), "{}", found[1].1);
    for (index, synonym) in [(2, r#""a""#), (3, r#""b""#), (4, r#""c""#)] {
        assert_eq!(found[index].0, "E0C-84");
        assert!(found[index].1.contains(synonym), "{}", found[index].1);
    }
}

#[test]
fn biz_6_1_2_value_checks_run_only_on_values_of_the_right_type() {
    assert_eq!(
        codes(r#"{"certification": {"status": "draft", "date": 20260230}}"#),
        ["E0C-03"]
    );
    assert_eq!(codes(r#"{"unit": {"ucum": ["k g"]}}"#), ["E0C-03"]);
    assert_eq!(
        codes(r#"{"translations": {"de": {"synonyms": ["a", "a", 1]}}}"#),
        ["E0C-03"]
    );
}

#[test]
fn biz_3_6_synonyms_are_compared_as_code_points() {
    assert!(
        validate(&with_business(
            r#"{"translations": {"de": {"synonyms": ["Erlös", "Erlo\u0308s", "erlös", "Erlös "]}}}"#
        ))
        .is_ok()
    );
}

#[test]
fn biz_6_1_2_tags_are_reported_in_their_written_order() {
    let found = rejected(&with_business(
        r#"{"translations": {"fr_FR": {"synonyms": ["x", "x"]}, "de_DE": {"synonyms": ["y", "y"]}}}"#,
    ));
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|(code, message)| (*code, message.as_str()))
        .collect();
    assert_eq!(found.len(), 4, "{found:?}");
    for (index, (code, text)) in [
        ("E0C-83", r#""fr_FR""#),
        ("E0C-83", r#""de_DE""#),
        ("E0C-84", r#""x""#),
        ("E0C-84", r#""y""#),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(found[index].0, code);
        assert!(found[index].1.contains(text), "{}", found[index].1);
    }
}

#[test]
fn biz_6_1_2_unit_members_are_checked_in_their_written_order() {
    let found = rejected(&with_business(
        r#"{"unit": {"ucum": "k g", "currency": "eur"}}"#,
    ));
    let codes: Vec<&str> = found.iter().map(|(code, _)| *code).collect();
    assert_eq!(codes, ["E0C-03", "E0C-81", "E0C-81"]);
    assert!(
        found[1].1.contains("`business.unit.ucum`"),
        "{}",
        found[1].1
    );
    assert!(
        found[2].1.contains("`business.unit.currency`"),
        "{}",
        found[2].1
    );
}
