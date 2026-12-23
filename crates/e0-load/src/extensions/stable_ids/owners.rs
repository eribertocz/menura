//! The `object` (DEP-2) of the elements that declare ids, for the message of `E0C-80`.

use crate::hashing::HashMap;
use crate::names::Name;
use crate::outline::{DeclaredName, ModelOutline};
use crate::pointer::JsonPointer;

/// The element that declares an id.
#[derive(Debug, Clone, Copy)]
pub(super) enum Owner<'entry> {
    /// The object an entry of ours is on: a dataset, field, dataset metric, relationship or
    /// metric, at its JSON Pointer.
    Element(&'entry JsonPointer),
    /// The row policy named `name` of the dataset at `dataset`.
    Policy {
        /// The JSON Pointer of the dataset.
        dataset: &'entry JsonPointer,
        /// The name of the policy, as written.
        name: &'entry str,
    },
}

/// The `object` of every element of a model, as DEP-2 writes it with normalized names, by
/// JSON Pointer.
pub(super) struct Objects {
    /// The `object` of each dataset, field, dataset metric, relationship and metric.
    objects: HashMap<JsonPointer, String>,
    /// The normalized name of each dataset, for the `object` of its policies.
    datasets: HashMap<JsonPointer, String>,
}

impl Objects {
    /// The objects of the elements of `model`.
    pub(super) fn new(model: &ModelOutline<'_>) -> Self {
        let mut objects = HashMap::default();
        let mut datasets = HashMap::default();
        for dataset in &model.datasets {
            let dataset_name = written(dataset.name.as_ref());
            objects.insert(dataset.pointer.clone(), format!("dataset:{dataset_name}"));
            for (prefix, elements) in [("field", &dataset.fields), ("metric", &dataset.metrics)] {
                for element in elements {
                    let name = written(element.name.as_ref());
                    objects.insert(
                        element.pointer.clone(),
                        format!("{prefix}:{dataset_name}.{name}"),
                    );
                }
            }
            datasets.insert(dataset.pointer.clone(), dataset_name);
        }
        for relationship in &model.relationships {
            let name = written(relationship.name.as_ref());
            objects.insert(relationship.pointer.clone(), format!("relationship:{name}"));
        }
        for metric in &model.metrics {
            let name = written(metric.name.as_ref());
            objects.insert(metric.pointer.clone(), format!("metric:{name}"));
        }
        Self { objects, datasets }
    }

    /// The `object` of `owner`.
    pub(super) fn object(&self, owner: Owner<'_>) -> String {
        match owner {
            Owner::Element(pointer) => self.objects.get(pointer).cloned().unwrap_or_default(),
            Owner::Policy { dataset, name } => {
                let dataset_name = self.datasets.get(dataset).map_or("", String::as_str);
                format!("policy:{dataset_name}.{}", Name::declared(name).as_str())
            }
        }
    }
}

/// The normalized text of a declared name; empty when it is not written, which a structurally
/// valid model never has.
fn written(name: Option<&DeclaredName<'_>>) -> String {
    name.map_or_else(String::new, |name| name.name.as_str().to_owned())
}
