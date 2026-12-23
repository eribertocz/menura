//! A population that names an unusable field is unusable: it has no `population` check, and
//! every semi-additive metric or temporal relationship that names it is unusable with the
//! query error codes of that field (E0-4.2a, E0H-4.3, VAL-2.20).

#![cfg(test)]

mod internal_model;

use internal_model::internal_model;
use menura_core::{Dialect, Handle, LoadOptions, integrity_checks, load};
use menura_model::internal_model::{DiagnosticCode, InternalModel};

fn handle(model: &str, catalog_schema: &str) -> Handle {
    load(
        model.as_bytes(),
        catalog_schema.as_bytes(),
        None,
        &LoadOptions::default(),
    )
    .unwrap()
}

fn temporal_handle() -> Handle {
    handle(
        include_str!("../../../conformance/models/val-temporal-unusable/model.yaml"),
        include_str!("../../../conformance/models/val-temporal-unusable/catalog-schema.json"),
    )
}

const SEMI_ADDITIVE_MODEL: &str =
    include_str!("../../../conformance/models/e0-unusable-population/model.yaml");
const SEMI_ADDITIVE_SCHEMA: &str =
    include_str!("../../../conformance/models/e0-unusable-population/catalog-schema.json");
const TEMPORAL_POPULATION_MODEL: &str =
    include_str!("../../../conformance/models/val-temporal-unusable-population/model.yaml");
const TEMPORAL_POPULATION_SCHEMA: &str = include_str!(
    "../../../conformance/models/val-temporal-unusable-population/catalog-schema.json"
);

fn semi_additive_handle() -> Handle {
    handle(SEMI_ADDITIVE_MODEL, SEMI_ADDITIVE_SCHEMA)
}

fn temporal_population_handle() -> Handle {
    handle(TEMPORAL_POPULATION_MODEL, TEMPORAL_POPULATION_SCHEMA)
}

fn codes(errors: &[DiagnosticCode]) -> Vec<&str> {
    errors.iter().map(DiagnosticCode::as_str).collect()
}

fn relationship_errors(model: &InternalModel) -> Vec<(String, Vec<String>)> {
    model
        .parts()
        .relationships
        .iter()
        .map(|relationship| {
            (
                relationship.name.as_str().to_owned(),
                codes(&relationship.query_errors)
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            )
        })
        .collect()
}

fn check_ids(handle: &Handle) -> Vec<String> {
    integrity_checks(handle, Dialect::Duckdb)
        .unwrap()
        .checks
        .into_iter()
        .map(|check| check.check_id)
        .collect()
}

#[test]
fn e0h_4_3_a_population_that_reads_an_unusable_valid_from_or_valid_to_has_no_check() {
    assert_eq!(
        check_ids(&temporal_handle()),
        ["population:CUSTOMER_HISTORY"]
    );
}

#[test]
fn e0h_4_3_only_the_usable_population_and_semi_additive_metric_have_checks() {
    assert_eq!(
        check_ids(&semi_additive_handle()),
        [
            "key_uniqueness:DEBT_CUSTOMERS",
            "orphan_keys:DEBT_CUSTOMERS",
            "population:ACTIVE_CUSTOMERS",
            "semi_additive:ACTIVE_BALANCE",
        ]
    );
}

#[test]
fn e0_4_2a_a_semi_additive_metric_that_names_an_unusable_population_is_unusable() {
    let model = internal_model(
        SEMI_ADDITIVE_MODEL.as_bytes(),
        SEMI_ADDITIVE_SCHEMA.as_bytes(),
    );
    let errors: Vec<(&str, Vec<&str>)> = model
        .parts()
        .metrics
        .iter()
        .map(|metric| (metric.name.as_str(), codes(&metric.query_errors)))
        .collect();
    assert_eq!(
        errors,
        [
            ("ACTIVE_BALANCE", vec![]),
            ("BROKEN_BALANCE", vec!["E0D-03"]),
            ("ROSTER_BALANCE", vec!["E0D-03"]),
        ]
    );
}

fn relationship_codes(name: &str) -> Vec<String> {
    relationship_errors(&internal_model(
        TEMPORAL_POPULATION_MODEL.as_bytes(),
        TEMPORAL_POPULATION_SCHEMA.as_bytes(),
    ))
    .into_iter()
    .find(|(relationship, _)| relationship == name)
    .map(|(_, codes)| codes)
    .unwrap()
}

#[test]
fn val_2_20_a_population_unusable_through_required_when_makes_the_relationship_unusable() {
    assert_eq!(relationship_codes("SALE_CUSTOMER_CONDITION"), ["E0D-03"]);
    assert!(relationship_codes("SALE_CUSTOMER").is_empty());
}

#[test]
fn val_2_20_a_population_unusable_through_entity_makes_the_relationship_unusable() {
    assert_eq!(relationship_codes("SALE_CUSTOMER_ENTITY"), ["E0D-03"]);
}

#[test]
fn val_2_3_a_relationship_whose_to_is_missing_reads_no_population_of_another_dataset() {
    // `SALE_MISSING` names `conditional_history`, which `customer_versions` declares and which
    // is unusable through `broken_flag`; its `to` is missing, so it has only its own code.
    assert_eq!(relationship_codes("SALE_MISSING"), ["E0D-05"]);
}

#[test]
fn e0h_4_3_a_population_unusable_through_required_when_or_entity_has_no_check() {
    assert_eq!(
        check_ids(&temporal_population_handle()),
        [
            "population:CUSTOMER_HISTORY",
            "temporal_orphans:SALE_CUSTOMER"
        ]
    );
}
