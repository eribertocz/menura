//! The stable-id extension in E0.c: SID-2.1, SID-2.4, SID-6.1.1 to SID-6.1.4 and SCY-5.1.5.
//!
//! The model documents of the `sid-*` conformance cases are read here at compile time, so the
//! rules are checked against the files the conformance suite uses.

use menura_contracts::types::audit_record::OssieFormat;

use crate::extensions::output::{Extensions, ExtensionsFailure};
use crate::extensions::{DEFAULT_NAMESPACE, validate_extensions};
use crate::read::read_document;
use crate::structure::validate_structure;

const FULL: &str = include_str!("../../../../../conformance/models/sid-biz-full/model.yaml");
const PARTIAL: &str =
    include_str!("../../../../../conformance/models/sid-6-1-4-partial-001/model.yaml");
const THREE: &str =
    include_str!("../../../../../conformance/models/sid-6-1-2-three-001/model.yaml");
const TWO_KINDS: &str =
    include_str!("../../../../../conformance/models/sid-6-1-2-two-kinds-001/model.yaml");
const ROW_ACCESS: &str =
    include_str!("../../../../../conformance/models/sid-6-1-2-row-access-001/model.yaml");
const INVALID: &str =
    include_str!("../../../../../conformance/models/sid-6-1-2-invalid-no-part-001/model.yaml");
const DEVELOPMENT: &str =
    include_str!("../../../../../conformance/models/sid-biz-development/model.yaml");

const CUSTOMERS_DATA: &str = "/semantic_model/0/datasets/0/custom_extensions/0/data";
const ORDERS_DATA: &str = "/semantic_model/0/datasets/1/custom_extensions/0/data";
const ORDER_ID_DATA: &str = "/semantic_model/0/datasets/1/fields/0/custom_extensions/0/data";
const MONTHLY_DATA: &str = "/semantic_model/0/datasets/2/custom_extensions/0/data";
const TOTAL_AMOUNT_DATA: &str = "/semantic_model/0/metrics/0/custom_extensions/0/data";

fn validate_in(model: &str, format: OssieFormat) -> Result<Extensions, ExtensionsFailure> {
    let document = read_document(model.as_bytes()).expect("the document is read");
    let structure = validate_structure(&document, format, None).expect("the structure is valid");
    validate_extensions(&document, &structure.semantic_model, DEFAULT_NAMESPACE)
}

/// The code, JSON Pointer and message of every rejecting diagnostic of `model`.
fn rejected_in(model: &str, format: OssieFormat) -> Vec<(&'static str, String, String)> {
    validate_in(model, format)
        .expect_err("the extensions are rejected")
        .errors
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code.as_str(),
                diagnostic.pointer.to_string(),
                diagnostic.message.clone(),
            )
        })
        .collect()
}

fn rejected(model: &str) -> Vec<(&'static str, String, String)> {
    rejected_in(model, OssieFormat::Release)
}

/// The code and JSON Pointer of every rejecting diagnostic of `model`.
fn codes(model: &str) -> Vec<(&'static str, String)> {
    rejected(model)
        .into_iter()
        .map(|(code, pointer, _)| (code, pointer))
        .collect()
}

/// `FULL` with one edit; `from` must occur in it.
fn edited(from: &str, to: &str) -> String {
    assert!(FULL.contains(from), "the model contains `{from}`");
    FULL.replacen(from, to, 1)
}

#[test]
fn sid_2_1_ids_on_every_allowed_element_are_accepted() {
    let extensions = validate_in(FULL, OssieFormat::Release).expect("the model is accepted");
    assert!(extensions.warnings.is_empty());
    let policy = &extensions.security.policies[0];
    assert_eq!(policy.id.as_deref(), Some("pol-region"));
    let development =
        validate_in(DEVELOPMENT, OssieFormat::Development).expect("the model is accepted");
    assert!(development.warnings.is_empty());
}

#[test]
fn sid_6_1_4_partial_ids_report_nothing() {
    let extensions = validate_in(PARTIAL, OssieFormat::Release).expect("the model is accepted");
    assert!(extensions.warnings.is_empty());
}

#[test]
fn sid_6_1_1_a_policy_id_is_checked_as_an_element_id() {
    let number = edited(r#""id": "pol-region""#, r#""id": 7"#);
    let syntax = edited(r#""id": "pol-region""#, r#""id": "pol region""#);
    assert_eq!(codes(&number), [("E0C-03", ORDERS_DATA.to_owned())]);
    assert_eq!(codes(&syntax), [("E0C-79", ORDERS_DATA.to_owned())]);
}

#[test]
fn sid_6_1_2_three_equal_ids_give_two_diagnostics_in_document_order() {
    let found = rejected(THREE);
    let located: Vec<(&str, &str)> = found
        .iter()
        .map(|(code, pointer, _)| (*code, pointer.as_str()))
        .collect();
    assert_eq!(
        located,
        [("E0C-80", ORDER_ID_DATA), ("E0C-80", MONTHLY_DATA)]
    );
    for (_, _, message) in &found {
        assert!(message.contains("`dataset:CUSTOMERS`"), "{message}");
    }
    assert!(found[0].2.contains(r#""DUP""#), "{}", found[0].2);
}

#[test]
fn sid_6_1_2_the_message_names_the_id_and_the_first_object() {
    let found = rejected(TWO_KINDS);
    assert_eq!(found.len(), 1);
    let (code, pointer, message) = &found[0];
    assert_eq!((*code, pointer.as_str()), ("E0C-80", ORDER_ID_DATA));
    assert!(message.contains(r#""ds-customers""#), "{message}");
    assert!(message.contains("`dataset:CUSTOMERS`"), "{message}");
}

#[test]
fn sid_6_1_2_the_own_id_of_an_element_comes_before_its_policy_ids() {
    let found = rejected(ROW_ACCESS);
    assert_eq!(found.len(), 1);
    let (code, pointer, message) = &found[0];
    assert_eq!((*code, pointer.as_str()), ("E0C-80", ORDERS_DATA));
    assert!(message.contains("`dataset:ORDERS`"), "{message}");
}

#[test]
fn sid_6_1_2_a_policy_is_named_by_its_dataset_and_normalized_name() {
    let model = edited(r#""id": "met-total-amount""#, r#""id": "POL-REGION""#);
    let found = rejected(&model);
    assert_eq!(found.len(), 1);
    let (code, pointer, message) = &found[0];
    assert_eq!((*code, pointer.as_str()), ("E0C-80", TOTAL_AMOUNT_DATA));
    assert!(
        message.contains("`policy:ORDERS.REGION_SCOPE`"),
        "{message}"
    );
}

#[test]
fn sid_6_1_2_an_invalid_id_takes_no_part() {
    assert_eq!(
        codes(INVALID),
        [
            ("E0C-79", ORDERS_DATA.to_owned()),
            ("E0C-79", MONTHLY_DATA.to_owned())
        ]
    );
}

#[test]
fn sid_6_1_2_an_id_of_the_wrong_type_takes_no_part() {
    let model = edited(r#""id": "ds-customers""#, r#""id": 1"#).replacen(
        r#""id": "ds-orders""#,
        r#""id": 1"#,
        1,
    );
    assert_eq!(
        codes(&model),
        [
            ("E0C-03", CUSTOMERS_DATA.to_owned()),
            ("E0C-03", ORDERS_DATA.to_owned())
        ]
    );
}

#[test]
fn sid_6_1_2_an_entry_rejected_by_the_common_rules_contributes_no_id() {
    let model = edited(
        r#""id": "ds-customers""#,
        r#""id": "met-total-amount", "colour": "blue""#,
    );
    assert_eq!(codes(&model), [("E0C-02", CUSTOMERS_DATA.to_owned())]);
}

#[test]
fn sid_6_1_2_a_repeated_entry_still_contributes_its_id() {
    let model = edited(
        r#"                data: '{"namespace": "menura", "version": 1, "id": "fld-order-id"}'"#,
        "                data: '{\"namespace\": \"menura\", \"version\": 1, \"id\": \"fld-order-id\"}'\n\
         \x20             - vendor_name: COMMON\n\
         \x20               data: '{\"namespace\": \"menura\", \"version\": 1, \"id\": \"ds-customers\"}'",
    );
    let second = "/semantic_model/0/datasets/1/fields/0/custom_extensions/1";
    assert_eq!(
        codes(&model),
        [
            ("E0C-04", second.to_owned()),
            ("E0C-80", format!("{second}/data"))
        ]
    );
}

#[test]
fn sid_6_1_2_a_policy_with_a_problem_contributes_no_id() {
    let model = edited(
        r#""roles": ["analyst"], "id": "pol-region""#,
        r#""roles": ["ghost"], "id": "ds-customers""#,
    );
    assert_eq!(codes(&model), [("E0C-47", ORDERS_DATA.to_owned())]);
}

#[test]
fn sid_6_1_3_summary_and_dataset_metric_ids_count() {
    let summary = edited(r#""id": "ds-orders-monthly""#, r#""id": "FLD-ORDER-ID""#);
    assert_eq!(codes(&summary), [("E0C-80", MONTHLY_DATA.to_owned())]);
    let development = DEVELOPMENT.replacen("id: met-total-amount", "id: met-order-total", 1);
    let found: Vec<(&str, String)> = rejected_in(&development, OssieFormat::Development)
        .into_iter()
        .map(|(code, pointer, _)| (code, pointer))
        .collect();
    assert_eq!(
        found,
        [(
            "E0C-80",
            "/metrics/0/nonportable_extensions/0/data".to_owned()
        )]
    );
}

#[test]
fn sid_6_1_1_each_invalid_id_is_reported_once_the_own_id_first() {
    let model = edited(
        r#""roles": ["analyst"], "id": "pol-region"}], "id": "ds-orders""#,
        r#""roles": ["analyst"], "id": "pol region"}, {"name": "second_scope", "condition": "region <> ''X''", "id": "-second"}], "id": "ds orders""#,
    );
    let found = rejected(&model);
    let located: Vec<(&str, &str)> = found
        .iter()
        .map(|(code, pointer, _)| (*code, pointer.as_str()))
        .collect();
    assert_eq!(
        located,
        [
            ("E0C-79", ORDERS_DATA),
            ("E0C-79", ORDERS_DATA),
            ("E0C-79", ORDERS_DATA)
        ]
    );
    assert!(
        found[0].2.starts_with("`id` \"ds orders\""),
        "{}",
        found[0].2
    );
    assert!(
        found[1].2.contains("item 0 of `row_access`"),
        "{}",
        found[1].2
    );
    assert!(
        found[2].2.contains("item 1 of `row_access`"),
        "{}",
        found[2].2
    );
}

#[test]
fn sid_6_1_2_an_invalid_policy_id_takes_no_part() {
    let model = edited(
        r#""roles": ["analyst"], "id": "pol-region"}]"#,
        r#""roles": ["analyst"], "id": "-ds-customers"}, {"name": "second_scope", "condition": "region <> ''X''", "id": "-ds-customers"}]"#,
    );
    assert_eq!(
        codes(&model),
        [
            ("E0C-79", ORDERS_DATA.to_owned()),
            ("E0C-79", ORDERS_DATA.to_owned())
        ]
    );
}
