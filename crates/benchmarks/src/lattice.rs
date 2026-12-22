//! The lattice models L(16f) of R8 and their `COUNT` query.
//!
//! A fact dataset `fact`, k = 16f layers of two datasets, and one last dataset `last`. The
//! fact and each dataset of a layer have one many-to-one relationship to each dataset of the
//! next layer, both datasets of the last layer one to `last`, and only `last` has a row
//! policy, scoped to the role of the security context of R5: 2k + 2 datasets.

use crate::catalog_document::render_catalog_schema;
use crate::datasets::{ColumnKind, Dataset, extension, field, key_field, roles_access};
use crate::inputs::ModelInputs;
use crate::metrics::Metric;
use crate::model_document::render_model;
use crate::model_shape::SweepSize;
use crate::queries::{BenchmarkQuery, wide_table};

/// The name of the fact dataset of every lattice model.
const FACT: &str = "fact";
/// The name of the last dataset, the only one with a row policy.
const LAST: &str = "last";
/// The name of the `COUNT` metric of the fact dataset.
const COUNT_METRIC: &str = "fact_count";

/// The name of dataset `side` (0 or 1) of layer `layer` (counted from 1).
fn layer_name(layer: usize, side: usize) -> String {
    let letter = if side == 0 { 'a' } else { 'b' };
    format!("layer_{layer:03}_{letter}")
}

/// The datasets one many-to-one relationship leads to from any dataset of layer `layer`
/// (layer 0 is the fact dataset): both datasets of the next layer, or `last` after layer k.
fn next_datasets(layer: usize, layers: usize) -> Vec<String> {
    if layer == layers {
        vec![LAST.to_owned()]
    } else {
        (0..2).map(|side| layer_name(layer + 1, side)).collect()
    }
}

fn lattice_dataset(name: String, layer: usize, layers: usize) -> Dataset {
    let mut fields = vec![key_field(&name)];
    fields.extend(
        next_datasets(layer, layers)
            .iter()
            .map(|next| key_field(next)),
    );
    Dataset {
        primary_key: vec![format!("{name}_id")],
        fields,
        extension: extension(roles_access()),
        name,
    }
}

fn last_dataset() -> Dataset {
    let policy = r#""row_access": [{"name": "last_scope", "condition": "last_region IN (USER_ATTRIBUTE('regions'))", "roles": ["analyst"]}]"#;
    Dataset {
        name: LAST.to_owned(),
        primary_key: vec![format!("{LAST}_id")],
        fields: vec![key_field(LAST), field("last_region", ColumnKind::Text)],
        extension: extension(&format!("{}, {policy}", roles_access())),
    }
}

/// The 2k + 2 datasets of the lattice with `layers` layers: the fact, the layers, the last.
fn lattice_datasets(layers: usize) -> Vec<Dataset> {
    let mut all = vec![lattice_dataset(FACT.to_owned(), 0, layers)];
    for layer in 1..=layers {
        all.extend((0..2).map(|side| lattice_dataset(layer_name(layer, side), layer, layers)));
    }
    all.push(last_dataset());
    all
}

/// Every many-to-one relationship of the lattice, as (`from`, `to`).
fn lattice_relationships(layers: usize) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = next_datasets(0, layers)
        .into_iter()
        .map(|next| (FACT.to_owned(), next))
        .collect();
    for layer in 1..=layers {
        for side in 0..2 {
            let from = layer_name(layer, side);
            all.extend(
                next_datasets(layer, layers)
                    .into_iter()
                    .map(|next| (from.clone(), next)),
            );
        }
    }
    all
}

/// The documents of the lattice model L(16f) for `size`. The same size always gives the
/// same bytes (R4).
#[must_use]
pub fn lattice_inputs(size: SweepSize) -> ModelInputs {
    let name = size.lattice_name();
    let layers = size.lattice_layers();
    let datasets = lattice_datasets(layers);
    let count = Metric {
        name: COUNT_METRIC.to_owned(),
        expression: format!("COUNT({FACT}.{FACT}_id)"),
        extension: None,
    };
    ModelInputs {
        name,
        model: render_model(name, &datasets, &lattice_relationships(layers), &[count]),
        catalog_schema: render_catalog_schema(name, datasets),
    }
}

/// The measured query of every lattice model: the `COUNT` metric of the fact dataset and no
/// dimension (R8).
#[must_use]
pub fn lattice_query() -> BenchmarkQuery {
    let none: [String; 0] = [];
    BenchmarkQuery {
        name: "lattice_count".to_owned(),
        document: wide_table(&none, &[COUNT_METRIC.to_owned()], ""),
    }
}
