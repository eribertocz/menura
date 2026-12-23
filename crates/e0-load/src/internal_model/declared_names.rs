//! The declared names of the datasets, fields and metrics, as the model document spells them
//! (E0D-1.4), which the JSON result binding writes (QRY-8.3).

use menura_model::internal_model::{DeclaredName, DeclaredNames, FieldPath, NormalizedName};

use super::located::normalized;
use crate::outline::{self, ModelOutline};

/// The declared name of every dataset, field, dataset metric and model metric of `model`
/// that has a name.
pub(super) fn declared_names(model: &ModelOutline<'_>) -> DeclaredNames {
    let mut names = DeclaredNames::default();
    let named_datasets = model
        .datasets
        .iter()
        .filter_map(|dataset| Some((dataset, dataset.name.as_ref()?)));
    for (dataset, dataset_name) in named_datasets {
        let dataset_key = normalized(&dataset_name.name);
        for (key, field) in named(&dataset.fields) {
            let path = FieldPath {
                dataset: dataset_key.clone(),
                field: key,
            };
            names.add_field(path, field);
        }
        for (key, metric) in named(&dataset.metrics) {
            names.add_dataset_metric(dataset_key.clone(), key, metric);
        }
        names.add_dataset(dataset_key, declared(dataset_name));
    }
    for (key, metric) in named(&model.metrics) {
        names.add_metric(key, metric);
    }
    names
}

/// The normalized and the declared name of each element of `elements` that has a name.
fn named<'list>(
    elements: &'list [outline::ElementOutline<'_>],
) -> impl Iterator<Item = (NormalizedName, DeclaredName)> + 'list {
    elements.iter().filter_map(|element| {
        let name = element.name.as_ref()?;
        Some((normalized(&name.name), declared(name)))
    })
}

/// The declared name `name`: the identifier text of a delimited name is its normalized text,
/// without quotes; a regular name keeps its text as written (E0D-1.4).
fn declared(name: &outline::DeclaredName<'_>) -> DeclaredName {
    if name.delimited {
        DeclaredName::new(name.name.as_str(), true)
    } else {
        DeclaredName::new(name.written.text, false)
    }
}
