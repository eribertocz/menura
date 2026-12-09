//! The `cardinality` of a development-line relationship sets the direction of its edges:
//! OSS-5.3, with E0E-2.2 and E0E-3.2 read on the exchanged sides.
//!
//! The model of the `oss-cardinality-*` conformance cases is read here at compile time.

use menura_contracts::admit_catalog_schema;
use menura_contracts::types::audit_record::OssieFormat;

use super::super::{Relationships, analyze_relationships};
use super::summary;
use crate::extensions::summaries::SummaryDatasets;
use crate::extensions::{DEFAULT_NAMESPACE, validate_extensions};
use crate::read::read_document;
use crate::references::resolve_references;
use crate::structure::validate_structure;

/// The model of the `oss-cardinality-*` conformance cases: `customers_to_visits` is
/// `OneToMany` from `customers` to `visits`, and `customer_profile` is `OneToOne` from
/// `customers` to `profiles`, whose `customer_id` is no key.
const MODEL: &str = include_str!("../../../../../conformance/models/oss-cardinality/model.yaml");

const CATALOG: &str =
    include_str!("../../../../../conformance/models/oss-cardinality/catalog-schema.json");

/// Runs E0.a to E0.e on the development-line model `model`, which loads.
fn analyze(model: &str) -> Relationships {
    let document = read_document(model.as_bytes()).expect("the document is read");
    let structure = validate_structure(&document, OssieFormat::Development, None)
        .expect("the structure is valid");
    let extensions = validate_extensions(&document, &structure.semantic_model, DEFAULT_NAMESPACE)
        .expect("the extensions are accepted");
    let catalog = admit_catalog_schema(CATALOG).expect("the catalog schema is admitted");
    let references =
        resolve_references(&document, &structure, &catalog, &SummaryDatasets::default())
            .expect("the references resolve");
    analyze_relationships(
        &document,
        &structure.semantic_model,
        &extensions,
        &references,
    )
}

/// Every edge as its relationship name, the dataset it leaves and the dataset it reaches, each
/// normalized name written in lower case.
fn edges(relationships: &Relationships) -> Vec<(String, String, String)> {
    let name = |index: usize| {
        relationships.graph.datasets[index]
            .name
            .as_str()
            .to_lowercase()
    };
    relationships
        .graph
        .edges
        .iter()
        .map(|edge| {
            (
                edge.name.as_str().to_lowercase(),
                name(edge.from.0),
                name(edge.to.0),
            )
        })
        .collect()
}

fn edge(name: &str, from: &str, to: &str) -> (String, String, String) {
    (name.to_owned(), from.to_owned(), to.to_owned())
}

#[test]
fn oss_5_3_one_to_many_is_one_edge_from_to_to_from() {
    let found = edges(&analyze(MODEL));
    assert!(found.contains(&edge("customers_to_visits", "visits", "customers")));
    assert!(!found.contains(&edge("customers_to_visits", "customers", "visits")));
}

#[test]
fn oss_5_3_one_to_one_is_two_edges_with_its_name() {
    let found = edges(&analyze(MODEL));
    assert_eq!(
        found,
        [
            edge("customers_to_visits", "visits", "customers"),
            edge("customer_profile", "customers", "profiles"),
            edge("customer_profile", "profiles", "customers"),
        ]
    );
}

#[test]
fn oss_5_3_the_two_edges_of_one_to_one_never_make_two_paths() {
    // A path never repeats a dataset (E0E-2.4), so no pair of datasets has several paths.
    let relationships = analyze(MODEL);
    assert!(relationships.several_paths.is_empty());
    assert!(
        summary(&relationships.warnings)
            .iter()
            .all(|(_, code, _)| *code != "W0E-01")
    );
}

#[test]
fn oss_5_3_w0e_02_tests_the_one_side_of_each_edge() {
    // `profiles.customer_id` is no key: the edge from `customers` to `profiles` gets `W0E-02`
    // at `to_columns`; `customers.customer_id` is the primary key, so the edge from `profiles`
    // and the edge of `customers_to_visits` get none.
    assert_eq!(
        summary(&analyze(MODEL).warnings),
        [("W0E-02", "W0E-02", "/relationships/1/to_columns".to_owned())]
    );
}

#[test]
fn oss_5_3_e0e_3_2_w0e_02_is_reported_once_for_each_side_whose_columns_are_no_key() {
    // Without the primary key of `customers`, the `OneToMany` relationship tests the columns of
    // its `from` dataset, and the `OneToOne` relationship gets `W0E-02` for each side.
    let model = MODEL.replacen("    primary_key: [customer_id]\n", "", 1);
    assert_eq!(
        summary(&analyze(&model).warnings),
        [
            (
                "W0E-02",
                "W0E-02",
                "/relationships/0/from_columns".to_owned()
            ),
            (
                "W0E-02",
                "W0E-02",
                "/relationships/1/from_columns".to_owned()
            ),
            ("W0E-02", "W0E-02", "/relationships/1/to_columns".to_owned()),
        ]
    );
}

#[test]
fn oss_5_3_an_invalid_one_to_one_relationship_is_reported_once() {
    let model = MODEL.replacen(
        "    to_columns: [customer_id]\n    cardinality: OneToOne\n",
        "    to_columns: [customer_id, tier]\n    cardinality: OneToOne\n",
        1,
    );
    let relationships = analyze(&model);
    assert_eq!(
        summary(&relationships.warnings),
        [("W0E-04", "E0E-01", "/relationships/1".to_owned())]
    );
    assert_eq!(relationships.unusable.len(), 1);
    assert_eq!(
        edges(&relationships),
        [edge("customers_to_visits", "visits", "customers")]
    );
}
