//! E0-4.2a: a dataset whose row policy reads an unusable field in its condition is unusable
//! (`E0H-01`), and so is every dataset that reaches it along many-to-one relationships; the
//! cause names the dataset of the policy and the first such policy by normalized name.

use menura_model::internal_model::{
    DiagnosticCode, ElementKind, InternalModel, RowAccessCause, RowAccessCut,
};

use super::{load, name};

const MODEL: &str =
    include_str!("../../../../../conformance/models/e0-row-policy-unusable-field/model.yaml");
const CATALOG: &str = include_str!(
    "../../../../../conformance/models/e0-row-policy-unusable-field/catalog-schema.json"
);

/// The expression of `customers.region`, which reads a missing column.
const MISSING_COLUMN: &str = "expression: 'regon'";

/// The expression of `customers.tier`, which reads its column.
const TIER_COLUMN: &str = "expression: 'tier'";

fn e0h_01() -> Vec<DiagnosticCode> {
    vec![DiagnosticCode::new("E0H-01")]
}

fn dataset_errors(model: &InternalModel, dataset: &str) -> Vec<DiagnosticCode> {
    model
        .dataset(&name(dataset))
        .expect("the dataset")
        .query_errors
        .clone()
}

fn cut_of(model: &InternalModel, kind: ElementKind, last: &str) -> Option<RowAccessCut> {
    model
        .parts()
        .unusable
        .iter()
        .find(|element| element.kind == kind && element.name.last() == Some(&name(last)))
        .and_then(|element| element.row_access_cut.clone())
}

fn policy_cut(dataset: &str, policy: &str) -> RowAccessCut {
    RowAccessCut {
        dataset: name(dataset),
        cause: RowAccessCause::Policy(name(policy)),
    }
}

/// The model with `from` replaced once by `to`.
fn with(from: &str, to: &str) -> InternalModel {
    assert!(MODEL.contains(from), "the model contains `{from}`");
    load(&MODEL.replacen(from, to, 1), CATALOG)
}

#[test]
fn e0_4_2a_a_dataset_whose_row_policy_reads_an_unusable_field_is_unusable() {
    let model = load(MODEL, CATALOG);

    assert_eq!(dataset_errors(&model, "customers"), e0h_01());
    assert_eq!(
        cut_of(&model, ElementKind::Dataset, "customers"),
        Some(policy_cut("customers", "customer_region"))
    );
}

#[test]
fn e0_4_2a_a_dataset_that_reaches_it_is_unusable_and_names_the_policy() {
    let model = load(MODEL, CATALOG);

    assert_eq!(dataset_errors(&model, "orders"), e0h_01());
    let expected = Some(policy_cut("customers", "customer_region"));
    assert_eq!(cut_of(&model, ElementKind::Dataset, "orders"), expected);
    assert_eq!(cut_of(&model, ElementKind::Metric, "order_total"), expected);
}

#[test]
fn e0_4_2a_a_dataset_that_does_not_reach_it_stays_usable() {
    let model = load(MODEL, CATALOG);

    assert_eq!(dataset_errors(&model, "stores"), Vec::new());
    let count = model.metric(&name("store_count")).expect("store_count");
    assert_eq!(count.query_errors, Vec::new());
}

#[test]
fn e0_4_2a_a_policy_over_usable_fields_keeps_the_dataset_usable() {
    let model = with(MISSING_COLUMN, "expression: 'region'");

    assert_eq!(dataset_errors(&model, "customers"), Vec::new());
    assert_eq!(dataset_errors(&model, "orders"), Vec::new());
}

#[test]
fn e0_4_2a_the_first_such_policy_by_normalized_name_is_named() {
    let model = with(TIER_COLUMN, "expression: 'tire'");

    assert_eq!(
        cut_of(&model, ElementKind::Dataset, "orders"),
        Some(policy_cut("customers", "customer_region"))
    );
}

#[test]
fn e0_4_2a_the_policy_cause_reports_no_new_warning() {
    let model = load(MODEL, CATALOG);

    let codes: Vec<&str> = model
        .parts()
        .warnings
        .iter()
        .map(|warning| warning.code.as_str())
        .collect();
    assert_eq!(codes, ["W0D-01"]);
}
