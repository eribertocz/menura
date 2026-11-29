//! A population that names an unusable field is unusable: it has no `population` check, and
//! every semi-additive metric or temporal relationship that names it is unusable with the
//! query error codes of that field (E0-4.2a, E0H-4.3, VAL-2.20).

#![cfg(test)]

use menura_core::{Dialect, Handle, LoadOptions, integrity_checks, load};
use menura_model::internal_model::DiagnosticCode;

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

fn semi_additive_handle() -> Handle {
    handle(
        include_str!("../../../conformance/models/e0-unusable-population/model.yaml"),
        include_str!("../../../conformance/models/e0-unusable-population/catalog-schema.json"),
    )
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
    let handle = semi_additive_handle();
    let errors: Vec<(&str, Vec<&str>)> = handle
        .model()
        .parts()
        .metrics
        .iter()
        .map(|metric| {
            (
                metric.name.as_str(),
                metric
                    .query_errors
                    .iter()
                    .map(DiagnosticCode::as_str)
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        errors,
        [
            ("ACTIVE_BALANCE", vec![]),
            ("BROKEN_BALANCE", vec!["E0D-03"])
        ]
    );
}
