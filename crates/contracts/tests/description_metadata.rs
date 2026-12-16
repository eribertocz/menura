//! The `id` and `business` members of a model description, contract version 1.4.0 (SID-4.2,
//! BIZ-4.1, DSC-3.11): decoded, written back unchanged and valid against the schema.

#![cfg(test)]

use menura_contracts::types::descriptions::{
    BusinessUnit, DescribedDataset, DescribedField, ModelDescriptionDocument,
};
use menura_contracts::{ContractKind, validate_structure};
use serde_json::{Value, json};

/// A description of contract version 1.4.0 with ids and business metadata on a dataset, a field
/// and a metric.
fn described() -> Value {
    json!({
        "contract": "menura.model_description",
        "contract_version": "1.4.0",
        "model_hash": "1".repeat(64),
        "security_fingerprint": "2".repeat(64),
        "datasets": [{
            "name": "ORDERS",
            "id": "ds-orders",
            "business": {
                "owner": "Finance analytics",
                "certification": {"status": "certified", "date": "2026-11-02", "authority": "Board"},
                "translations": {"zh-Hant-TW": {"display_name": "訂單"}, "fr": {"display_name": "Cafe\u{301}"}}
            },
            "fields": [{
                "reference": "ORDERS.AMOUNT",
                "logical_type": {"kind": "decimal", "precision": 10, "scale": 2},
                "is_time": false,
                "time_grains": [],
                "id": "urn:acme:field:amount",
                "business": {"unit": {"currency": "EUR"}}
            }],
            "sql_metrics": []
        }],
        "metrics": [{
            "reference": "ORDER_COUNT",
            "logical_type": {"kind": "integer", "bits": 64, "signed": true},
            "kind": "base",
            "reachable_datasets": ["ORDERS"],
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "business": {
                "unit": {"ucum": "{orders}"},
                "translations": {"de-DE": {"synonyms": ["Bestellungen", " Aufträge"]}}
            }
        }],
        "ambiguous_paths": []
    })
}

#[test]
fn sid_4_2_ids_and_business_metadata_are_written_back_unchanged() {
    let document = described();
    assert_eq!(
        validate_structure(ContractKind::ModelDescription, &document),
        Ok(())
    );
    let decoded: ModelDescriptionDocument = serde_json::from_value(document.clone()).unwrap();
    assert_eq!(decoded.datasets[0].id.as_deref(), Some("ds-orders"));
    let field = &decoded.datasets[0].fields[0];
    assert_eq!(
        field
            .business
            .as_ref()
            .and_then(|business| business.unit.clone()),
        Some(BusinessUnit::Currency("EUR".to_owned()))
    );
    assert_eq!(serde_json::to_value(&decoded).unwrap(), document);
}

#[test]
fn dsc_3_11_absent_members_are_not_written() {
    let mut document = described();
    let field = &mut document["datasets"][0]["fields"][0];
    field.as_object_mut().unwrap().remove("id");
    field.as_object_mut().unwrap().remove("business");
    let decoded: ModelDescriptionDocument = serde_json::from_value(document.clone()).unwrap();
    let written = serde_json::to_value(&decoded).unwrap();
    assert!(written["datasets"][0]["fields"][0].get("id").is_none());
    assert!(
        written["datasets"][0]["fields"][0]
            .get("business")
            .is_none()
    );
    assert_eq!(written, document);
}

#[test]
fn biz_4_1_a_dataset_has_no_unit() {
    let mut dataset = described()["datasets"][0].clone();
    dataset["business"]["unit"] = json!({"currency": "EUR"});
    assert!(serde_json::from_value::<DescribedDataset>(dataset).is_err());
}

#[test]
fn biz_4_1_a_unit_names_exactly_one_code_system() {
    let mut field = described()["datasets"][0]["fields"][0].clone();
    field["business"]["unit"] = json!({"currency": "EUR", "ucum": "kg"});
    assert!(serde_json::from_value::<DescribedField>(field).is_err());
}
