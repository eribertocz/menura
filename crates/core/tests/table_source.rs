//! A development-line dataset `source` written as a table source object (OSS-5.6): read as its
//! canonical text wherever a `source` is read as text, and kept as read by `migrate`
//! (MIG-3.3).

#![cfg(test)]

use menura_core::{LoadOptions, OssieFormat, dependencies, load, migrate};
use serde_json::{Value, json};

const MODEL: &str = include_str!("../../../conformance/models/oss-table-source/model.yaml");
const SCHEMA: &str =
    include_str!("../../../conformance/models/oss-table-source/catalog-schema.json");
const OBJECT_SOURCE: &str = "source: {kind: table, identifier: [main, orders]}";

fn development() -> LoadOptions {
    let mut options = LoadOptions::default();
    options.ossie_format = OssieFormat::Development;
    options
}

/// The definition hash and the `sources` of the dataset `orders` of `model`.
fn orders_dependencies(model: &str) -> (String, Option<Vec<String>>) {
    let handle = load(model.as_bytes(), SCHEMA.as_bytes(), None, &development()).unwrap();
    let document = dependencies(&handle).unwrap();
    let orders = document
        .datasets
        .into_iter()
        .find(|entry| entry.object == "dataset:ORDERS")
        .expect("orders is listed");
    (orders.definition_hash.to_string(), orders.sources)
}

#[test]
fn oss_5_6_table_source_hash_005_the_string_and_the_object_give_the_same_definition_hash() {
    assert!(MODEL.contains(OBJECT_SOURCE));
    let string = MODEL.replace(OBJECT_SOURCE, r#"source: '"main"."orders"'"#);
    let object = orders_dependencies(MODEL);
    assert_eq!(object, orders_dependencies(&string));
    assert_eq!(object.1, Some(vec![r#""main"."orders""#.to_owned()]));
}

#[test]
fn mig_3_3_table_source_001_migrate_keeps_the_object_source_unchanged() {
    let report = migrate(MODEL.as_bytes(), &development()).expect("the model is migrated");
    assert!(report.changes.is_empty());
    let model: Value = serde_json::to_value(&report.model).unwrap();
    assert_eq!(
        model["datasets"][0]["source"],
        json!({"kind": "table", "identifier": ["main", "orders"]})
    );
}
