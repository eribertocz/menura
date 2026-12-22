//! Each outcome of OSS-2.7a on synthetic inputs.

use std::collections::BTreeSet;

use serde_json::json;

use super::*;

fn field(name: &str) -> Element {
    Element {
        kind: ElementKind::Field,
        name: name.to_owned(),
        metrics_in: None,
    }
}

fn fixture() -> Value {
    json!({
        "datasets": [{"name": "sales", "fields": [
            {"name": "amount", "expression": {"sql": "amount"}},
            {"name": "share", "expression": {"sql": "amount / SUM(amount) OVER ()"}}
        ], "metrics": [{"name": "total", "expression": {"sql": "SUM(amount)"}}]}],
        "metrics": [{"name": "revenue", "expression": {"sql": "SUM(sales.amount)"}}]
    })
}

fn listed(references: &[&str]) -> BTreeSet<String> {
    references
        .iter()
        .map(|reference| (*reference).to_owned())
        .collect()
}

#[test]
fn oss_2_7a_elements_are_found_by_kind_and_scope() {
    assert_eq!(
        element_pointer(&fixture(), &field("sales.share")).as_deref(),
        Some("/datasets/0/fields/1")
    );
    let dataset_metric = Element {
        kind: ElementKind::Metric,
        name: "sales.total".to_owned(),
        metrics_in: Some("sales".to_owned()),
    };
    assert_eq!(
        element_pointer(&fixture(), &dataset_metric).as_deref(),
        Some("/datasets/0/metrics/0")
    );
    let model_metric = Element {
        kind: ElementKind::Metric,
        name: "revenue".to_owned(),
        metrics_in: None,
    };
    assert_eq!(
        element_pointer(&fixture(), &model_metric).as_deref(),
        Some("/metrics/0")
    );
    assert_eq!(element_pointer(&fixture(), &field("sales.missing")), None);
}

#[test]
fn oss_2_7a_portable_through_describe_when_listed() {
    let described = Described {
        listed: Some(listed(&["SALES.AMOUNT"])),
        warning_pointers: Vec::new(),
    };
    let outcome = describe_outcome(&described, &field("sales.amount"), "/datasets/0/fields/0");
    assert_eq!(outcome, Outcome::Portable);
}

#[test]
fn oss_2_7a_dropped_diagnosed_when_omitted_with_a_warning_inside_the_element() {
    let described = Described {
        listed: Some(listed(&["SALES.AMOUNT"])),
        warning_pointers: vec!["/datasets/0/fields/1/expression".to_owned()],
    };
    let outcome = describe_outcome(&described, &field("sales.share"), "/datasets/0/fields/1");
    assert_eq!(outcome, Outcome::DroppedDiagnosed);
}

#[test]
fn oss_2_7a_dropped_silent_when_omitted_without_a_warning_at_the_element() {
    let described = Described {
        listed: Some(listed(&["SALES.AMOUNT"])),
        warning_pointers: vec![String::new(), "/datasets/0/fields/10".to_owned()],
    };
    let outcome = describe_outcome(&described, &field("sales.share"), "/datasets/0/fields/1");
    assert_eq!(outcome, Outcome::DroppedSilent);
}

#[test]
fn oss_2_7a_rejected_when_the_load_fails() {
    let outcome = describe_outcome(
        &Described::default(),
        &field("sales.amount"),
        "/datasets/0/fields/0",
    );
    assert_eq!(outcome, Outcome::Rejected);
    assert_eq!(
        migrate_outcome(
            &Err("E0B-02".to_owned()),
            &fixture(),
            "/datasets/0/fields/0"
        ),
        Ok(Outcome::Rejected)
    );
}

#[test]
fn oss_2_7a_portable_through_migrate_only_with_the_same_text_and_no_change() {
    let pointer = "/datasets/0/fields/0";
    assert_eq!(
        migrate_outcome(&Ok((fixture(), true)), &fixture(), pointer),
        Ok(Outcome::Portable)
    );
    assert!(migrate_outcome(&Ok((fixture(), false)), &fixture(), pointer).is_err());
    let mut rewritten = fixture();
    rewritten["datasets"][0]["fields"][0]["expression"]["sql"] = json!("\"amount\"");
    assert!(migrate_outcome(&Ok((rewritten, true)), &fixture(), pointer).is_err());
}
