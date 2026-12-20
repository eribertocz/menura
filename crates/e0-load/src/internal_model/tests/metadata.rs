//! Stable ids and business metadata in the internal model (E0H-2 "Descriptions", SID-1.2,
//! SID-2.3, SID-3.4, BIZ-3.6, BIZ-5.1, BIZ-5.2, E0H-3.4).
//!
//! `sid-biz-full` declares an id on every element and business metadata where it is allowed;
//! `sid-biz-plain` is the same document without them, so every other node keeps its place.

use std::collections::BTreeMap;

use menura_model::internal_model::{InternalModel, ModelParts, RecordedCheck};
use menura_model::json::JsonForm;

use super::{load, name};

const FULL: &str = include_str!("../../../../../conformance/models/sid-biz-full/model.yaml");
const PLAIN: &str = include_str!("../../../../../conformance/models/sid-biz-plain/model.yaml");
const CATALOG: &str =
    include_str!("../../../../../conformance/models/sid-biz-full/catalog-schema.json");

fn full() -> InternalModel {
    load(FULL, CATALOG)
}

fn plain() -> InternalModel {
    load(PLAIN, CATALOG)
}

fn text(value: &str) -> JsonForm {
    JsonForm::text(value)
}

fn object(members: &[(&str, JsonForm)]) -> JsonForm {
    JsonForm::Object(
        members
            .iter()
            .map(|(member, value)| ((*member).to_owned(), value.clone()))
            .collect::<BTreeMap<_, _>>(),
    )
}

#[test]
fn sid_2_3_every_id_is_kept_exactly_as_declared() {
    let model = full();
    let parts = model.parts();
    let orders = parts
        .datasets
        .iter()
        .find(|dataset| dataset.name == name("ORDERS"))
        .expect("orders");
    assert_eq!(orders.descriptions.id.as_deref(), Some("ds-orders"));
    assert_eq!(orders.row_policies[0].id.as_deref(), Some("pol-region"));
    let amount = orders
        .fields
        .iter()
        .find(|field| field.name == name("AMOUNT"))
        .expect("amount");
    assert_eq!(
        amount.descriptions.id.as_deref(),
        Some("urn:acme:field:amount")
    );
    assert_eq!(
        parts.relationships[0].descriptions.id.as_deref(),
        Some("rel-orders-customer")
    );
    let summary = parts
        .datasets
        .iter()
        .find(|dataset| dataset.name == name("ORDERS_MONTHLY"))
        .expect("the summary");
    assert_eq!(
        summary.descriptions.id.as_deref(),
        Some("ds-orders-monthly")
    );
    let order_count = parts
        .metrics
        .iter()
        .find(|metric| metric.name == name("ORDER_COUNT"))
        .expect("order_count");
    assert_eq!(
        order_count.descriptions.id.as_deref(),
        Some("550e8400-e29b-41d4-a716-446655440000")
    );
    assert_eq!(parts.descriptions.id, None);
}

#[test]
fn biz_3_6_business_metadata_is_kept_as_declared() {
    let model = full();
    let total_amount = model
        .parts()
        .metrics
        .iter()
        .find(|metric| metric.name == name("TOTAL_AMOUNT"))
        .expect("total_amount");
    let expected = object(&[
        ("unit", object(&[("currency", text("EUR"))])),
        ("owner", text("Finance analytics")),
        (
            "certification",
            object(&[("status", text("certified")), ("date", text("2026-11-02"))]),
        ),
        (
            "translations",
            object(&[
                (
                    "de-DE",
                    object(&[
                        ("display_name", text("Umsatz")),
                        ("description", text("Fakturierter Nettoumsatz")),
                        (
                            "synonyms",
                            JsonForm::List(vec![text("Erlös"), text("Erlöse")]),
                        ),
                    ]),
                ),
                (
                    "fr",
                    object(&[("display_name", text("Chiffre d'affaires"))]),
                ),
                (
                    "en-GB",
                    object(&[("synonyms", JsonForm::List(vec![text("revenue")]))]),
                ),
            ]),
        ),
    ]);
    assert_eq!(total_amount.descriptions.business.as_ref(), Some(&expected));
}

#[test]
fn sid_1_2_a_model_without_ids_or_business_has_neither() {
    let model = plain();
    let parts: &ModelParts = model.parts();
    for dataset in &parts.datasets {
        assert_eq!(dataset.descriptions.id, None);
        assert_eq!(dataset.descriptions.business, None);
        assert!(
            dataset
                .row_policies
                .iter()
                .all(|policy| policy.id.is_none())
        );
        for field in &dataset.fields {
            assert_eq!(
                (&field.descriptions.id, &field.descriptions.business),
                (&None, &None)
            );
        }
    }
    for metric in &parts.metrics {
        assert_eq!(
            (&metric.descriptions.id, &metric.descriptions.business),
            (&None, &None)
        );
    }
}

#[test]
fn biz_5_1_ids_and_business_metadata_change_the_model_hash() {
    assert_ne!(full().hash(), plain().hash());
    let without_business = FULL.replacen(
        r#", "business": {"unit": {"currency": "EUR"}, "owner": "Finance analytics"}"#,
        "",
        1,
    );
    assert_ne!(load(&without_business, CATALOG).hash(), full().hash());
    let other_id = FULL.replacen(r#""id": "pol-region""#, r#""id": "pol-region-2""#, 1);
    assert_ne!(load(&other_id, CATALOG).hash(), full().hash());
}

/// The definition hashes of the summaries and of the recorded checks of `model`.
fn definition_hashes(model: &InternalModel) -> Vec<String> {
    let parts = model.parts();
    let summaries = parts
        .summaries
        .iter()
        .map(|summary| summary.definition_hash.to_string());
    let checks = parts
        .checks
        .iter()
        .map(|check: &RecordedCheck| format!("{}={}", check.check_id, check.definition_hash));
    summaries.chain(checks).collect()
}

#[test]
fn e0h_3_4_ids_and_business_metadata_are_in_the_model_hash_only() {
    let (full, plain) = (full(), plain());
    let hashes = definition_hashes(&full);
    assert!(hashes.len() > 1, "the model has a summary and checks");
    assert_eq!(hashes, definition_hashes(&plain));
}

#[test]
fn sid_3_4_an_id_is_outside_every_definition_hash() {
    let model = full();
    let without_ids = PLAIN;
    assert_eq!(
        definition_hashes(&model),
        definition_hashes(&load(without_ids, CATALOG))
    );
}

#[test]
fn biz_5_2_business_metadata_is_outside_every_definition_hash() {
    let without_business = FULL.replace(r#", "business": {"unit": {"currency": "EUR"}}"#, "");
    assert_ne!(without_business, FULL);
    assert_eq!(
        definition_hashes(&load(&without_business, CATALOG)),
        definition_hashes(&full())
    );
}
