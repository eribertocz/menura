//! Stable ids and business metadata in the model description (SID-4.2, BIZ-4.1 to BIZ-4.3,
//! DSC-3.11): written only for listed elements that declare them, and changing nothing else.
//!
//! `sid-biz-full` declares an id on every element and business metadata on every dataset,
//! field and metric; `sid-biz-plain` is the same document without them.

#![cfg(test)]

mod support;

use menura_contracts::{ContractKind, validate_structure};
use menura_core::{DescribeResult, Handle, LoadOptions, describe};
use serde_json::Value;
use support::{context, handle_with};

const FULL: &str = include_str!("../../../conformance/models/sid-biz-full/model.yaml");
const PLAIN: &str = include_str!("../../../conformance/models/sid-biz-plain/model.yaml");
const CATALOG: &str = include_str!("../../../conformance/models/sid-biz-full/catalog-schema.json");

/// The description of `model` for an analyst, as JSON, checked against its schema.
fn description(model: &str) -> Value {
    let handle: Handle = handle_with(model, CATALOG, None, &LoadOptions::default());
    let DescribeResult::Description(document) =
        describe(&handle, context("analyst-1", &["analyst"], "{}").as_bytes())
    else {
        panic!("the context is admitted");
    };
    let value = serde_json::to_value(&document).unwrap();
    assert_eq!(
        validate_structure(ContractKind::ModelDescription, &value),
        Ok(())
    );
    value
}

/// Every listed dataset, field and metric of `description`.
fn listed(description: &Value) -> Vec<Value> {
    let datasets = description["datasets"].as_array().unwrap();
    datasets
        .iter()
        .cloned()
        .chain(
            datasets
                .iter()
                .flat_map(|dataset| dataset["fields"].as_array().unwrap().clone()),
        )
        .chain(description["metrics"].as_array().unwrap().clone())
        .collect()
}

/// `description` without the `id` and `business` members of its elements, and with the model
/// hash of `model_hash` wherever it appears.
fn without_metadata(mut description: Value, model_hash: &Value) -> Value {
    fn strip(element: &mut Value, model_hash: &Value) {
        if let Some(members) = element.as_object_mut() {
            members.remove("id");
            members.remove("business");
            if let Some(source) = members.get_mut("ai_context").map(|ai| &mut ai["source"]) {
                source["model_hash"] = model_hash.clone();
            }
        }
    }
    description["model_hash"] = model_hash.clone();
    for dataset in description["datasets"].as_array_mut().unwrap() {
        strip(dataset, model_hash);
        for field in dataset["fields"].as_array_mut().unwrap() {
            strip(field, model_hash);
        }
    }
    for metric in description["metrics"].as_array_mut().unwrap() {
        strip(metric, model_hash);
    }
    description
}

#[test]
fn sid_4_2_ids_and_business_change_no_other_member_of_the_description() {
    let with = description(FULL);
    let without = description(PLAIN);
    assert_eq!(without_metadata(with, &without["model_hash"]), without);
}

#[test]
fn dsc_3_11_an_element_without_an_id_or_business_has_neither_member() {
    for element in listed(&description(PLAIN)) {
        assert!(element.get("id").is_none(), "{element}");
        assert!(element.get("business").is_none(), "{element}");
    }
}

#[test]
fn dsc_3_11_every_listed_element_of_the_full_model_shows_its_id() {
    let elements = listed(&description(FULL));
    assert_eq!(elements.len(), 12);
    assert!(elements.iter().all(|element| element["id"].is_string()));
}

#[test]
fn biz_4_3_business_metadata_carries_no_trust_label() {
    for element in listed(&description(FULL)) {
        if let Some(business) = element.get("business") {
            assert!(business.get("trust").is_none(), "{business}");
            assert!(business.get("source").is_none(), "{business}");
        }
    }
}
