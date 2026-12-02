//! `integrity_checks`: the coverage grain and base relation every `summary` check carries from
//! contract version 1.5.0, and the checks they leave unchanged (CHK-5.6).

#![cfg(test)]

use menura_contracts::types::common::Grain;
use menura_contracts::types::descriptions::{CheckKind, IntegrityCheck, IntegrityChecksDocument};
use menura_contracts::{ContractKind, ContractVersion};
use menura_core::{Dialect, LoadOptions, integrity_checks, load};
use serde_json::Value;

const SUMMARIES_MODEL: &str = include_str!("../../../conformance/models/chk-summaries/model.yaml");
const SUMMARIES_CATALOG: &str =
    include_str!("../../../conformance/models/chk-summaries/catalog-schema.json");
const JOINED_MODEL: &str = include_str!("../../../conformance/models/e5-summary-join/model.yaml");
const JOINED_CATALOG: &str =
    include_str!("../../../conformance/models/e5-summary-join/catalog-schema.json");

const MONTHLY: &str = "summary:ORDERS_MONTHLY";
const DAILY: &str = "summary:ORDERS_DAILY_LOCAL";

/// The monthly summary's coverage dimension, as the conformance model writes it.
const MONTH_GRAIN: &str = r#""grain": "month"}"#;

fn document(model: &str, catalog_schema: &str) -> IntegrityChecksDocument {
    let handle = load(
        model.as_bytes(),
        catalog_schema.as_bytes(),
        None,
        &LoadOptions::default(),
    )
    .unwrap();
    integrity_checks(&handle, Dialect::Duckdb).unwrap()
}

fn check(document: &IntegrityChecksDocument, id: &str) -> IntegrityCheck {
    document
        .checks
        .iter()
        .find(|check| check.check_id == id)
        .cloned()
        .unwrap()
}

#[test]
fn chk_5_6_the_document_is_written_at_contract_version_1_5_0() {
    let document = document(SUMMARIES_MODEL, SUMMARIES_CATALOG);
    assert_eq!(
        document.contract_version,
        ContractVersion::parse("1.5.0").unwrap()
    );
    assert_eq!(
        document.contract_version,
        ContractKind::IntegrityChecks.latest_version()
    );
}

#[test]
fn chk_5_6_a_month_summary_over_a_day_base_states_its_coverage_grain_and_base() {
    // The base field `order_date` is a date, so the base is partitioned by day (CHK-7.4).
    let monthly = check(&document(SUMMARIES_MODEL, SUMMARIES_CATALOG), MONTHLY);
    assert_eq!(monthly.coverage_grain, Some(Grain::Month));
    assert_eq!(monthly.base.as_deref(), Some("shop.orders"));
    assert!(monthly.sources.contains(&"shop.orders".to_owned()));
}

#[test]
fn chk_5_6_a_day_summary_states_its_coverage_grain() {
    let daily = check(&document(SUMMARIES_MODEL, SUMMARIES_CATALOG), DAILY);
    assert_eq!(daily.coverage_grain, Some(Grain::Day));
    assert_eq!(daily.base.as_deref(), Some("shop.orders"));
}

#[test]
fn chk_5_6_an_iso_week_summary_states_the_week_grain() {
    assert_eq!(SUMMARIES_MODEL.matches(MONTH_GRAIN).count(), 1);
    let weekly_model = SUMMARIES_MODEL.replace(MONTH_GRAIN, r#""grain": "week"}"#);
    let weekly = check(&document(&weekly_model, SUMMARIES_CATALOG), MONTHLY);
    assert_eq!(weekly.coverage_grain, Some(Grain::Week));
    assert_eq!(weekly.base.as_deref(), Some("shop.orders"));
    let written = serde_json::to_value(&weekly).unwrap();
    assert_eq!(written["coverage_grain"], "week");
}

#[test]
fn chk_5_6_the_definition_hash_is_unchanged_from_1_4_0() {
    // The hashes the 1.4.0 document of this model carried.
    let document = document(SUMMARIES_MODEL, SUMMARIES_CATALOG);
    assert_eq!(
        check(&document, MONTHLY).definition_hash.as_str(),
        "039f186acb703dde8ee7c74133475d7af695bc8681314df14789ea66517fdbaa"
    );
    assert_eq!(
        check(&document, DAILY).definition_hash.as_str(),
        "d8e47f1aa2d41f1be9e4ae1ecafe4691d9952d4880e867ab39fabe7ac9e3fe1b"
    );
}

#[test]
fn chk_5_6_only_summary_checks_carry_the_members() {
    let document = document(JOINED_MODEL, JOINED_CATALOG);
    assert!(
        document
            .checks
            .iter()
            .any(|check| check.kind == CheckKind::Summary)
    );
    assert!(
        document
            .checks
            .iter()
            .any(|check| check.kind != CheckKind::Summary)
    );
    for check in &document.checks {
        let is_summary = check.kind == CheckKind::Summary;
        assert_eq!(
            check.coverage_grain.is_some(),
            is_summary,
            "{}",
            check.check_id
        );
        assert_eq!(check.base.is_some(), is_summary, "{}", check.check_id);
    }
}

#[test]
fn chk_5_6_non_summary_checks_keep_their_1_4_0_members() {
    let document = document(JOINED_MODEL, JOINED_CATALOG);
    let members_of_1_4_0 = [
        "check_id",
        "definition_hash",
        "kind",
        "parameters",
        "sources",
        "sql",
        "target",
    ];
    for check in document
        .checks
        .iter()
        .filter(|check| check.kind != CheckKind::Summary)
    {
        let Value::Object(written) = serde_json::to_value(check).unwrap() else {
            panic!("a check is written as an object");
        };
        let mut members: Vec<&str> = written.keys().map(String::as_str).collect();
        members.sort_unstable();
        assert_eq!(members, members_of_1_4_0, "{}", check.check_id);
    }
}
