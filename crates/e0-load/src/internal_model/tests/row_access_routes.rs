//! E0-4.2a, E0H-2.3: a dataset with at least one route to a dataset with `row_access` that
//! goes through an unusable relationship is unusable (`E0H-01`), even if other routes stay
//! usable, because one of its row policies could not be propagated; propagation reports no new
//! warning.

use menura_model::internal_model::{
    DiagnosticCode, ElementKind, InternalModel, RowAccessCause, RowAccessCut,
};

use menura_contracts::types::audit_record::OssieFormat;

use super::{load, load_in_format, name};

const MODEL: &str =
    include_str!("../../../../../conformance/models/e0-row-access-unreachable/model.yaml");
const CATALOG: &str =
    include_str!("../../../../../conformance/models/e0-row-access-unreachable/catalog-schema.json");
const PARTIAL_MODEL: &str =
    include_str!("../../../../../conformance/models/e0-row-access-partial-route/model.yaml");
const PARTIAL_CATALOG: &str = include_str!(
    "../../../../../conformance/models/e0-row-access-partial-route/catalog-schema.json"
);

/// The relationship made unusable by `E0E-01`.
const BROKEN: &str = "from_columns: [customer_id, region]";

fn unreachable() -> InternalModel {
    load(MODEL, CATALOG)
}

/// The model with the relationship repaired, so the route is usable.
fn repaired() -> InternalModel {
    assert!(MODEL.contains(BROKEN), "the model contains `{BROKEN}`");
    load(
        &MODEL.replacen(BROKEN, "from_columns: [customer_id]", 1),
        CATALOG,
    )
}

/// The model with a second, usable relationship from `orders` to `customers`.
fn with_usable_route() -> InternalModel {
    let second = "    metrics:\n";
    let route = "      - name: orders_customers_by_id\n        from: orders\n        to: customers\n        \
                 from_columns: [customer_id]\n        to_columns: [customer_id]\n";
    assert!(
        MODEL.contains(second),
        "the model has semantic-model metrics"
    );
    load(
        &MODEL.replacen(second, &format!("{route}{second}"), 1),
        CATALOG,
    )
}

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

#[test]
fn e0_4_2a_a_dataset_whose_every_route_to_row_access_is_unusable_is_unusable() {
    let model = unreachable();

    assert_eq!(dataset_errors(&model, "orders"), e0h_01());
    let unusable = model
        .parts()
        .unusable
        .iter()
        .find(|element| element.kind == ElementKind::Dataset && element.name == [name("orders")])
        .expect("orders is unusable");
    assert_eq!(unusable.query_errors, e0h_01());
    assert_eq!(unusable.load_warning, None);
}

#[test]
fn e0_4_2a_e0h_01_propagates_to_the_fields_and_metrics_that_read_the_dataset() {
    let model = unreachable();

    let amount = model
        .dataset(&name("orders"))
        .and_then(|dataset| dataset.field(&name("amount")))
        .expect("orders.amount");
    assert_eq!(amount.query_errors, e0h_01());
    let total = model.metric(&name("order_total")).expect("order_total");
    assert_eq!(total.query_errors, e0h_01());
}

#[test]
fn e0_4_2a_the_dataset_with_row_access_stays_usable() {
    assert_eq!(dataset_errors(&unreachable(), "customers"), Vec::new());
}

#[test]
fn e0_4_2a_a_repaired_route_keeps_the_dataset_usable() {
    assert_eq!(dataset_errors(&repaired(), "orders"), Vec::new());
}

#[test]
fn e0_4_2a_a_second_usable_route_to_the_same_dataset_does_not_restore_it() {
    assert_eq!(dataset_errors(&with_usable_route(), "orders"), e0h_01());
}

#[test]
fn e0_4_2a_a_usable_route_to_another_policy_does_not_hide_the_unusable_one() {
    let model = load(PARTIAL_MODEL, PARTIAL_CATALOG);

    assert_eq!(dataset_errors(&model, "orders"), e0h_01());
    assert_eq!(dataset_errors(&model, "stores"), Vec::new());
    assert_eq!(dataset_errors(&model, "suppliers"), Vec::new());
}

#[test]
fn e0_4_2a_e0h_01_adds_no_warning() {
    let codes: Vec<String> = unreachable()
        .parts()
        .warnings
        .iter()
        .map(|warning| warning.code.as_str().to_owned())
        .collect();
    assert_eq!(codes, ["W0E-04"]);
}

fn cut_of(model: &InternalModel, kind: ElementKind, last: &str) -> Option<RowAccessCut> {
    model
        .parts()
        .unusable
        .iter()
        .find(|element| element.kind == kind && element.name.last() == Some(&name(last)))
        .and_then(|element| element.row_access_cut.clone())
}

fn cut(dataset: &str, relationship: &str) -> RowAccessCut {
    RowAccessCut {
        dataset: name(dataset),
        cause: RowAccessCause::Relationship(name(relationship)),
    }
}

#[test]
fn e0_4_2a_e0h_01_records_the_dataset_and_the_unusable_relationship() {
    let model = load(PARTIAL_MODEL, PARTIAL_CATALOG);

    let expected = Some(cut("orders", "orders_suppliers"));
    assert_eq!(cut_of(&model, ElementKind::Dataset, "orders"), expected);
    assert_eq!(cut_of(&model, ElementKind::Field, "amount"), expected);
    assert_eq!(cut_of(&model, ElementKind::Metric, "order_total"), expected);
}

#[test]
fn e0_4_2a_the_cut_is_not_part_of_the_model_hash() {
    let model = unreachable();
    let mut parts = model.parts().clone();
    for element in &mut parts.unusable {
        element.row_access_cut = None;
    }
    assert_eq!(
        super::super::hashing::model_hash(&parts),
        model.hash().clone()
    );
}

/// A development-line model where `customers` has `row_access` and the only relationship
/// between `customers` and `orders`, written from `customers`, is unusable (`E0E-01`) and
/// declares `cardinality`.
fn development_model(cardinality: &str) -> String {
    format!(
        "version: \"0.3.0.dev0\"\nname: cardinality_routes\n\
         nonportable_extensions:\n  - vendor_name: COMMON\n    data: {{namespace: menura, version: 1, \
         security_context: {{roles: [analyst], attributes: [{{name: regions, type: \"list<text>\"}}]}}}}\n\
         datasets:\n  - name: customers\n    source: shop.customers\n    primary_key: [customer_id]\n    \
         fields:\n      - {{name: customer_id, expression: {{sql: customer_id}}}}\n      \
         - {{name: region, expression: {{sql: region}}}}\n    nonportable_extensions:\n      \
         - vendor_name: COMMON\n        data: {{namespace: menura, version: 1, access: {{mode: roles, roles: [analyst]}}, \
         row_access: [{{name: customer_region, condition: \"region IN (USER_ATTRIBUTE('regions'))\"}}]}}\n  \
         - name: orders\n    source: shop.orders\n    primary_key: [order_id]\n    \
         fields:\n      - {{name: order_id, expression: {{sql: order_id}}}}\n      \
         - {{name: customer_id, expression: {{sql: customer_id}}}}\n      \
         - {{name: region, expression: {{sql: region}}}}\n    nonportable_extensions:\n      \
         - vendor_name: COMMON\n        data: {{namespace: menura, version: 1, access: {{mode: roles, roles: [analyst]}}}}\n\
         relationships:\n  - name: customers_orders\n    from: customers\n    to: orders\n    \
         from_columns: [customer_id, region]\n    to_columns: [customer_id]\n    cardinality: {cardinality}\n"
    )
}

fn development(cardinality: &str) -> InternalModel {
    load_in_format(
        &development_model(cardinality),
        CATALOG,
        OssieFormat::Development,
    )
}

#[test]
fn oss_5_3_e0h_2_3_a_one_to_many_route_runs_from_its_to_side() {
    // `customers_orders` is `OneToMany` from `customers`, so its step runs from `orders` to
    // `customers`: `orders` loses its route to the row policies of `customers`.
    let model = development("OneToMany");
    assert_eq!(dataset_errors(&model, "orders"), e0h_01());
    assert_eq!(dataset_errors(&model, "customers"), Vec::new());
}

#[test]
fn oss_5_3_e0h_2_3_a_one_to_one_route_runs_both_ways() {
    // `customers_orders` is `OneToOne`, so it also has a step from `orders` to `customers`, and
    // `orders` loses its route to the row policies of `customers`. The unusable edge from
    // `customers` reaches `orders`, which reaches `customers` in the declared graph, so E0H-01
    // also applies to `customers`, as for any cycle of two relationships.
    let model = development("OneToOne");
    assert_eq!(dataset_errors(&model, "orders"), e0h_01());
    assert_eq!(dataset_errors(&model, "customers"), e0h_01());
}

#[test]
fn oss_5_3_e0h_2_3_a_many_to_one_route_runs_as_written() {
    // As written, the step runs from `customers` to `orders`, which has no row policies.
    let model = development("ManyToOne");
    assert_eq!(dataset_errors(&model, "orders"), Vec::new());
    assert_eq!(dataset_errors(&model, "customers"), Vec::new());
}
