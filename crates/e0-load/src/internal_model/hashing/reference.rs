//! The model hash written as one JSON tree, as E0 computed it before the hashed document was
//! streamed (R11, R13): the streaming hash must give the same bytes, so the hash of every
//! conformance model and of a model of the size of R1 is unchanged.

#![expect(
    clippy::disallowed_methods,
    reason = "the test reads the conformance models from the repository"
)]

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use menura_contracts::hash_value;
use menura_contracts::types::audit_record::{LoadOptions, OssieFormat};
use menura_model::internal_model::{ModelParts, PathCount, RelationshipGraph};
use serde_json::Value as Json;

use super::super::documents::{
    dataset, descriptions, metric, name, object, relationship, security_context, text,
};
use super::{check, edges, model_hash, pair, summary, unusable};
use crate::load_model;

/// The hashed document of `parts` as one JSON tree.
fn document(parts: &ModelParts) -> Json {
    object([
        ("name", name(&parts.name)),
        ("descriptions", descriptions(&parts.descriptions)),
        (
            "datasets",
            Json::Array(parts.datasets.iter().map(dataset).collect()),
        ),
        (
            "relationships",
            Json::Array(parts.relationships.iter().map(relationship).collect()),
        ),
        ("graph", graph(&parts.graph)),
        (
            "metrics",
            Json::Array(parts.metrics.iter().map(metric).collect()),
        ),
        (
            "security_context",
            parts
                .security_context
                .as_ref()
                .map_or(Json::Null, security_context),
        ),
        (
            "summaries",
            Json::Array(parts.summaries.iter().map(summary).collect()),
        ),
        (
            "checks",
            Json::Array(parts.checks.iter().map(check).collect()),
        ),
        (
            "unusable",
            Json::Array(parts.unusable.iter().map(unusable).collect()),
        ),
    ])
}

fn graph(graph: &RelationshipGraph) -> Json {
    let reachability = &graph.reachability;
    let datasets = reachability
        .datasets()
        .iter()
        .map(|dataset| {
            let from = reachability
                .index_of(dataset)
                .expect("the dataset is indexed");
            let reached = reachability
                .reached(from)
                .map(|(target, paths)| {
                    object([
                        (
                            "dataset",
                            name(reachability.name_of(target).expect("the target is named")),
                        ),
                        (
                            "paths",
                            text(match paths {
                                PathCount::One => "one",
                                PathCount::Several => "several",
                            }),
                        ),
                    ])
                })
                .collect();
            object([
                ("dataset", name(dataset)),
                ("reached", Json::Array(reached)),
            ])
        })
        .collect();
    object([
        ("edges", edges(graph)),
        ("reachability", Json::Array(datasets)),
        (
            "several_paths",
            Json::Array(graph.several_paths.iter().map(pair).collect()),
        ),
    ])
}

fn options(format: OssieFormat) -> LoadOptions {
    LoadOptions {
        grant_authenticated_to_all: false,
        ossie_format: format,
        namespace: "menura".to_owned(),
        model_name: None,
        data_source: None,
    }
}

/// Asserts that the streaming hash of `model` against `catalog` is the hash of its tree, in
/// the first format that loads it; returns whether one did.
fn same_hash(model: &[u8], catalog: &[u8], context: &str) -> bool {
    let loaded = [OssieFormat::Release, OssieFormat::Development]
        .into_iter()
        .find_map(|format| load_model(model, catalog, &options(format)).ok());
    let Some(loaded) = loaded else {
        return false;
    };
    let parts = loaded.model.parts();
    assert_eq!(model_hash(parts), hash_value(&document(parts)), "{context}");
    true
}

fn conformance_models() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/models");
    let mut directories: Vec<PathBuf> = fs::read_dir(root)
        .expect("the conformance models are listed")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    directories.sort();
    directories
}

#[test]
fn e0h_3_2_the_streaming_hash_is_the_tree_hash_on_the_conformance_models() {
    let mut loaded = 0;
    for directory in conformance_models() {
        let model = fs::read(directory.join("model.yaml")).expect("the model is read");
        let catalog = fs::read(directory.join("catalog-schema.json")).expect("the catalog");
        if same_hash(&model, &catalog, &directory.display().to_string()) {
            loaded += 1;
        }
    }
    assert!(loaded > 100, "only {loaded} conformance models load");
}

/// A model with the datasets of R1: `sales` joined to 300 star datasets and to the first of a
/// chain of 196, each dataset of the chain joined to the next.
fn r1_sized_model() -> (String, String) {
    const STAR: usize = 300;
    const CHAIN: usize = 196;
    let mut datasets: Vec<(String, Vec<String>)> = Vec::new();
    let mut relationships: Vec<(String, String)> = Vec::new();
    let mut sales = vec!["sales_id".to_owned(), "amount".to_owned()];
    for index in 1..=STAR {
        let star = format!("star_{index:03}");
        sales.push(format!("{star}_id"));
        relationships.push(("sales".to_owned(), star.clone()));
        datasets.push((star.clone(), vec![format!("{star}_id")]));
    }
    sales.push("chain_001_id".to_owned());
    relationships.push(("sales".to_owned(), "chain_001".to_owned()));
    for index in 1..=CHAIN {
        let chain = format!("chain_{index:03}");
        let mut fields = vec![format!("{chain}_id")];
        if index < CHAIN {
            let next = format!("chain_{:03}", index + 1);
            fields.push(format!("{next}_id"));
            relationships.push((chain.clone(), next));
        }
        datasets.push((chain, fields));
    }
    datasets.push(("sales".to_owned(), sales));
    (
        model_text(&datasets, &relationships),
        catalog_text(&datasets),
    )
}

fn model_text(datasets: &[(String, Vec<String>)], relationships: &[(String, String)]) -> String {
    let mut text =
        String::from("version: \"0.1.1\"\nsemantic_model:\n  - name: r1_sized\n    datasets:\n");
    for (dataset, fields) in datasets {
        write!(
            text,
            "      - name: {dataset}\n        source: bench.main.{dataset}\n        primary_key: [{}]\n        fields:\n",
            fields[0]
        )
        .expect("the text is written");
        for field in fields {
            write!(
                text,
                "          - name: {field}\n            expression: {{dialects: [{{dialect: ANSI_SQL, expression: '{field}'}}]}}\n"
            )
            .expect("the text is written");
        }
    }
    text.push_str("    relationships:\n");
    for (from, to) in relationships {
        write!(
            text,
            "      - name: {from}_{to}\n        from: {from}\n        to: {to}\n        from_columns: [{to}_id]\n        to_columns: [{to}_id]\n"
        )
        .expect("the text is written");
    }
    text.push_str(
        "    metrics:\n      - name: total_amount\n        expression: {dialects: [{dialect: ANSI_SQL, expression: 'SUM(sales.amount)'}]}\n",
    );
    text
}

fn catalog_text(datasets: &[(String, Vec<String>)]) -> String {
    let mut sorted: Vec<&(String, Vec<String>)> = datasets.iter().collect();
    sorted.sort_by(|left, right| left.0.cmp(&right.0));
    let relations: Vec<String> = sorted
        .iter()
        .map(|(dataset, fields)| {
            let columns: Vec<String> = fields
                .iter()
                .map(|field| {
                    format!(
                        r#"{{"name": "{field}", "logical_type": {{"kind": "integer", "bits": 32, "signed": true}}, "physical_type": "INTEGER", "nullable": false}}"#
                    )
                })
                .collect();
            format!(
                r#"{{"source": "bench.main.{dataset}", "columns": [{}]}}"#,
                columns.join(", ")
            )
        })
        .collect();
    format!(
        r#"{{"contract": "menura.catalog_schema", "contract_version": "1.1.0", "document_id": {{"origin": "test:r1_sized", "snapshot": "r1_sized"}}, "engine": {{"name": "duckdb", "version": "2.0.0"}}, "relations": [{}]}}"#,
        relations.join(", ")
    )
}

#[test]
fn e0h_3_2_the_streaming_hash_is_the_tree_hash_on_a_model_of_the_size_of_r1() {
    let (model, catalog) = r1_sized_model();
    assert!(
        same_hash(model.as_bytes(), catalog.as_bytes(), "r1_sized"),
        "the model of the size of R1 loads"
    );
}
