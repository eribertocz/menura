//! Stable ids in the model-dependency document and the model diff of two loaded models
//! (SID-4.1, SID-5.4, SID-6.1.3, DEP-3.10, DEP-4.4), and business metadata outside both
//! (BIZ-4.4).
//!
//! The models are the conformance models `sid-biz-full`, which declares an id on every element
//! and business metadata on every dataset, field and metric, `sid-biz-plain`, the same document
//! without them, `sid-biz-describe`, which adds an unusable field, and `sid-biz-development`,
//! whose dataset metric declares an id. Each changed model is a textual edit of one of them.

#![cfg(test)]

mod support;

use menura_contracts::{ContractKind, validate_structure};
use menura_core::{Handle, LoadOptions, OssieFormat, dependencies, diff};
use serde_json::{Value, json};
use support::handle_with;

const FULL: &str = include_str!("../../../conformance/models/sid-biz-full/model.yaml");
const PLAIN: &str = include_str!("../../../conformance/models/sid-biz-plain/model.yaml");
const CATALOG: &str = include_str!("../../../conformance/models/sid-biz-full/catalog-schema.json");
const DESCRIBED: &str = include_str!("../../../conformance/models/sid-biz-describe/model.yaml");
const DEVELOPMENT: &str =
    include_str!("../../../conformance/models/sid-biz-development/model.yaml");
const DEVELOPMENT_CATALOG: &str =
    include_str!("../../../conformance/models/sid-biz-development/catalog-schema.json");

fn load(model: &str) -> Handle {
    handle_with(model, CATALOG, None, &LoadOptions::default())
}

/// The model-dependency document of `handle` as JSON, checked against its schema.
fn dependency_document(handle: &Handle) -> Value {
    let document = dependencies(handle).unwrap();
    let value = serde_json::to_value(&document).unwrap();
    assert_eq!(
        validate_structure(ContractKind::ModelDependencies, &value),
        Ok(())
    );
    value
}

/// The `id` of the entry of `object` in the list `kind` of `document`, `Null` when it has none.
fn id_of(document: &Value, kind: &str, object: &str) -> Value {
    let entry = document[kind]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["object"] == object)
        .unwrap_or_else(|| panic!("no entry {object}"));
    entry.get("id").cloned().unwrap_or(Value::Null)
}

/// The `changes` of the diff of the models `old` and `new`, both against `catalog`, checked
/// against the schema of the model diff.
fn changes_between(old: &str, new: &str, catalog: &str) -> Vec<Value> {
    let options = LoadOptions::default();
    let old = dependencies(&handle_with(old, catalog, None, &options)).unwrap();
    let new = dependencies(&handle_with(new, catalog, None, &options)).unwrap();
    let document = serde_json::to_value(diff(&old, &new).unwrap()).unwrap();
    assert_eq!(
        validate_structure(ContractKind::ModelDiff, &document),
        Ok(())
    );
    document["changes"].as_array().unwrap().clone()
}

/// `text` with `from` replaced once by `to`.
fn edited(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "`{from}` occurs once");
    text.replacen(from, to, 1)
}

#[test]
fn sid_4_1_every_kind_of_entry_carries_its_id() {
    let document = dependency_document(&load(FULL));
    for (kind, object, id) in [
        ("datasets", "dataset:ORDERS", "ds-orders"),
        (
            "relationships",
            "relationship:ORDERS_CUSTOMER",
            "rel-orders-customer",
        ),
        ("fields", "field:ORDERS.AMOUNT", "urn:acme:field:amount"),
        (
            "metrics",
            "metric:ORDER_COUNT",
            "550e8400-e29b-41d4-a716-446655440000",
        ),
        ("policies", "policy:ORDERS.REGION_SCOPE", "pol-region"),
    ] {
        assert_eq!(id_of(&document, kind, object), json!(id), "{object}");
    }
}

#[test]
fn sid_4_1_an_element_without_an_id_has_no_id_member() {
    let document = dependency_document(&load(PLAIN));
    for kind in ["datasets", "relationships", "fields", "metrics", "policies"] {
        for entry in document[kind].as_array().unwrap() {
            assert!(entry.get("id").is_none(), "{entry}");
        }
    }
}

#[test]
fn sid_6_1_3_summaries_and_unusable_elements_keep_their_ids() {
    let document = dependency_document(&load(DESCRIBED));
    assert_eq!(
        id_of(&document, "datasets", "dataset:ORDERS_MONTHLY"),
        json!("ds-orders-monthly")
    );
    let discount = document["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["object"] == "field:ORDERS.DISCOUNT")
        .unwrap();
    assert_eq!(discount["usable"], json!(false));
    assert_eq!(discount["id"], json!("fld-order-discount"));
}

#[test]
fn sid_6_1_3_a_dataset_metric_keeps_its_id() {
    let options = LoadOptions {
        ossie_format: OssieFormat::Development,
        ..LoadOptions::default()
    };
    let handle = handle_with(DEVELOPMENT, DEVELOPMENT_CATALOG, None, &options);
    let document = dependency_document(&handle);
    assert_eq!(
        id_of(&document, "metrics", "metric:ORDERS.ORDER_TOTAL"),
        json!("met-order-total")
    );
    assert_eq!(
        id_of(&document, "metrics", "metric:TOTAL_AMOUNT"),
        json!("met-total-amount")
    );
}

#[test]
fn biz_4_4_business_metadata_is_in_no_model_dependency_entry() {
    let text = dependency_document(&load(FULL)).to_string();
    for declared in ["business", "Finance analytics", "EUR", "certified"] {
        assert!(!text.contains(declared), "`{declared}` appears");
    }
}

#[test]
fn dep_3_10_definition_hashes_are_equal_with_and_without_ids_and_business() {
    let with = dependency_document(&load(FULL));
    let without = dependency_document(&load(PLAIN));
    let hashes = |document: &Value| -> Vec<(Value, Value)> {
        ["datasets", "relationships", "fields", "metrics", "policies"]
            .iter()
            .flat_map(|kind| document[*kind].as_array().unwrap().clone())
            .map(|entry| (entry["object"].clone(), entry["definition_hash"].clone()))
            .collect()
    };
    assert_eq!(hashes(&with), hashes(&without));
    assert_eq!(changes_between(PLAIN, FULL, CATALOG), Vec::<Value>::new());
}

#[test]
fn biz_4_4_an_owner_or_certification_change_is_no_change() {
    let owner = edited(
        FULL,
        r#""owner": "Customer success""#,
        r#""owner": "Revenue operations""#,
    );
    assert_eq!(changes_between(FULL, &owner, CATALOG), Vec::<Value>::new());
    let certification = edited(
        FULL,
        r#""certification": {"status": "deprecated"}"#,
        r#""certification": {"status": "certified", "date": "2026-12-01"}"#,
    );
    assert_eq!(
        changes_between(FULL, &certification, CATALOG),
        Vec::<Value>::new()
    );
}

#[test]
fn sid_5_4_a_field_renamed_under_its_id_changes_the_metrics_that_read_it() {
    let renamed = edited(
        &edited(
            FULL,
            "          - name: amount\n",
            "          - name: net_amount\n",
        ),
        "expression: SUM(orders.amount)",
        "expression: SUM(orders.net_amount)",
    );
    let renamed = edited(
        &renamed,
        r#""base_aggregate": "SUM(orders.amount)""#,
        r#""base_aggregate": "SUM(orders.net_amount)""#,
    );
    let changes = changes_between(FULL, &renamed, CATALOG);
    assert!(changes.contains(&json!({
        "object": "field:ORDERS.AMOUNT", "change": "removed",
        "renamed_to": "field:ORDERS.NET_AMOUNT", "definition_changed": true
    })));
    assert!(changes.contains(&json!({
        "object": "field:ORDERS.NET_AMOUNT", "change": "added",
        "renamed_from": "field:ORDERS.AMOUNT", "definition_changed": true
    })));
    assert!(changes.contains(&json!({"object": "metric:TOTAL_AMOUNT", "change": "changed"})));
    assert!(
        !changes
            .iter()
            .any(|change| change["object"] == "metric:ORDER_COUNT")
    );
}

#[test]
fn dep_4_4_a_metric_renamed_under_its_id_has_a_changed_definition() {
    let renamed = edited(
        FULL,
        "      - name: order_count\n",
        "      - name: orders_placed\n",
    );
    assert_eq!(
        changes_between(FULL, &renamed, CATALOG),
        vec![
            json!({
                "object": "metric:ORDERS_PLACED", "change": "added",
                "renamed_from": "metric:ORDER_COUNT", "definition_changed": true
            }),
            json!({
                "object": "metric:ORDER_COUNT", "change": "removed",
                "renamed_to": "metric:ORDERS_PLACED", "definition_changed": true
            }),
        ]
    );
}

#[test]
fn dep_4_4_a_field_moved_under_its_name_keeps_its_definition() {
    let mut catalog: Value = serde_json::from_str(CATALOG).unwrap();
    let orders = catalog["relations"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|relation| relation["source"] == "shop.orders")
        .unwrap();
    orders["columns"].as_array_mut().unwrap().push(json!({
        "name": "name", "logical_type": {"kind": "text"},
        "physical_type": "VARCHAR", "nullable": false
    }));
    let catalog = catalog.to_string();
    let name_field = "          - name: name\n            expression: {dialects: [{dialect: ANSI_SQL, expression: name}]}\n            custom_extensions:\n              - vendor_name: COMMON\n                data: '{\"namespace\": \"menura\", \"version\": 1, \"id\": \"fld-customer-name\", \"business\": {\"owner\": \"CRM team\"}}'\n";
    let without = edited(FULL, name_field, "");
    let moved = edited(
        &without,
        "          - name: order_date\n",
        &format!("{name_field}          - name: order_date\n"),
    );
    assert_eq!(
        changes_between(FULL, &moved, &catalog),
        vec![
            json!({
                "object": "field:CUSTOMERS.NAME", "change": "removed",
                "renamed_to": "field:ORDERS.NAME", "definition_changed": false
            }),
            json!({
                "object": "field:ORDERS.NAME", "change": "added",
                "renamed_from": "field:CUSTOMERS.NAME", "definition_changed": false
            }),
        ]
    );
}

#[test]
fn dep_4_4_an_id_changed_on_one_element_is_a_removal_then_an_addition() {
    let changed = edited(
        FULL,
        r#""id": "fld-order-region""#,
        r#""id": "fld-order-zone""#,
    );
    assert_eq!(
        changes_between(FULL, &changed, CATALOG),
        vec![
            json!({"object": "field:ORDERS.REGION", "change": "removed"}),
            json!({"object": "field:ORDERS.REGION", "change": "added"}),
        ]
    );
}
