//! What every part of the assembly reads: the substage outputs, the model outline, the
//! compiled variants, the types and the usability of each element.

use menura_model::expression::Expression;
use menura_model::internal_model::{Descriptions, TypedValue, ValueType};
use serde_json::{Map, Value as Json};

use super::ModelInput;
use super::index::ModelIndex;
use super::located::{descriptions, extension_json_form};
use super::trees::compiled;
use super::usability::Usability;
use crate::classification::ClassifiedMetric;
use crate::expressions::ExpressionPlace;
use crate::extensions::Population;
use crate::extensions::additivity::DeclaredAdditivity;
use crate::extensions::business::BUSINESS;
use crate::extensions::security::RowPolicy;
use crate::extensions::security::resolution::DatasetAccessOf;
use crate::extensions::stable_ids::ID;
use crate::hashing::HashMap;
use crate::outline::ModelOutline;
use crate::pointer::JsonPointer;
use crate::read::Node;
use crate::structure::CompiledVariant;
use crate::typing::TypedElement;

/// The shared, read-only state of one assembly.
pub(super) struct Assembly<'model, 'document> {
    /// The model document.
    pub(super) document: &'document Node,
    /// The substage outputs.
    pub(super) input: &'model ModelInput<'model, 'document>,
    /// The elements of the model, by name.
    pub(super) index: ModelIndex<'model, 'document>,
    /// The usability of every element, after propagation.
    pub(super) usability: Usability,
    variants: HashMap<&'model JsonPointer, CompiledVariant<'document>>,
    types: HashMap<&'model JsonPointer, &'model TypedElement>,
    /// The extension keys of the entry of ours of each object that has one; E0.c succeeded, so
    /// an object has at most one (E0C-2.2).
    extensions: HashMap<&'model JsonPointer, &'model Map<String, Json>>,
    /// The classified metrics, by pointer; the first one when two share it.
    classified: HashMap<&'model JsonPointer, &'model ClassifiedMetric>,
    /// The additivity declarations, by the pointer of their metric; the first one when two
    /// share it.
    additivity: HashMap<&'model JsonPointer, &'model DeclaredAdditivity>,
    /// The access, row policies and populations of each dataset.
    datasets: DatasetLookups<'model>,
}

/// What the assembly reads about each dataset, by the dataset's pointer.
struct DatasetLookups<'model> {
    /// The resolved access of each dataset; the first one when two share a pointer.
    accesses: HashMap<&'model JsonPointer, &'model DatasetAccessOf>,
    /// The row policies of each dataset, in document order.
    policies: HashMap<&'model JsonPointer, Vec<&'model RowPolicy>>,
    /// The populations each dataset declares, in document order.
    populations: HashMap<&'model JsonPointer, Vec<&'model Population>>,
}

impl<'model> DatasetLookups<'model> {
    fn new(input: &'model ModelInput<'model, '_>) -> Self {
        let extensions = &input.extensions;
        Self {
            accesses: first_by_pointer(
                input
                    .access
                    .datasets
                    .iter()
                    .map(|access| (&access.dataset, access)),
            ),
            policies: all_by_pointer(
                extensions
                    .security
                    .policies
                    .iter()
                    .map(|policy| (&policy.dataset, policy)),
            ),
            populations: all_by_pointer(
                extensions
                    .populations
                    .iter()
                    .map(|population| (&population.dataset, population)),
            ),
        }
    }
}

impl<'model, 'document> Assembly<'model, 'document> {
    /// The assembly state of `model`.
    pub(super) fn new(
        document: &'document Node,
        input: &'model ModelInput<'model, 'document>,
        model: &'model ModelOutline<'document>,
        usability: Usability,
    ) -> Self {
        Self {
            document,
            input,
            index: ModelIndex::new(model),
            usability,
            variants: input
                .structure
                .expressions
                .iter()
                .map(|expression| (&expression.pointer, expression.variant))
                .collect(),
            types: input
                .typing
                .elements
                .iter()
                .chain(&input.derived_typing.elements)
                .map(|element| (&element.pointer, element))
                .collect(),
            extensions: input
                .extensions
                .entries
                .iter()
                .map(|entry| (&entry.object_pointer, &entry.extensions))
                .collect(),
            classified: first_by_pointer(
                input
                    .classification
                    .metrics
                    .iter()
                    .map(|metric| (&metric.pointer, metric)),
            ),
            additivity: first_by_pointer(
                input
                    .extensions
                    .additivity
                    .iter()
                    .map(|declaration| (&declaration.metric, &declaration.additivity)),
            ),
            datasets: DatasetLookups::new(input),
        }
    }

    /// The resolved access of the dataset at `pointer`, when E0.c resolved one.
    pub(super) fn dataset_access(&self, pointer: &JsonPointer) -> Option<&'model DatasetAccessOf> {
        self.datasets.accesses.get(pointer).copied()
    }

    /// The row policies of the dataset at `pointer`, in document order.
    pub(super) fn row_policies(&self, pointer: &JsonPointer) -> &[&'model RowPolicy] {
        self.datasets
            .policies
            .get(pointer)
            .map_or(&[], Vec::as_slice)
    }

    /// The populations the dataset at `pointer` declares, in document order.
    pub(super) fn populations(&self, pointer: &JsonPointer) -> &[&'model Population] {
        self.datasets
            .populations
            .get(pointer)
            .map_or(&[], Vec::as_slice)
    }

    /// The classification of the metric at `pointer`, when E0.g classified it.
    pub(super) fn classified(&self, pointer: &JsonPointer) -> Option<&'model ClassifiedMetric> {
        self.classified.get(pointer).copied()
    }

    /// The additivity declared for the metric at `pointer`, when it has a declaration.
    pub(super) fn declared_additivity(
        &self,
        pointer: &JsonPointer,
    ) -> Option<&'model DeclaredAdditivity> {
        self.additivity.get(pointer).copied()
    }

    /// The descriptions of the element at `pointer`, with the `id` and `business` of its entry
    /// of ours, as declared (E0H-2 "Descriptions", SID-2.3, BIZ-3.6).
    pub(super) fn descriptions(&self, pointer: &JsonPointer) -> Descriptions {
        let extensions = self.extensions.get(pointer);
        let key = |name: &str| extensions.and_then(|members| members.get(name));
        Descriptions {
            id: key(ID).and_then(Json::as_str).map(str::to_owned),
            business: key(BUSINESS).map(extension_json_form),
            ..descriptions(self.document, pointer)
        }
    }

    /// The normalized tree of the element at `pointer`, when its compiled variant parses.
    pub(super) fn tree(&self, pointer: &JsonPointer, place: ExpressionPlace) -> Option<Expression> {
        self.variants
            .get(pointer)
            .and_then(|variant| compiled(*variant, place))
    }

    /// The type E0.f found for the element at `pointer`.
    pub(super) fn typed(&self, pointer: &JsonPointer) -> Option<TypedValue> {
        let element = self.types.get(pointer)?;
        Some(TypedValue {
            value_type: element.typed.logical().map_or(ValueType::Null, |logical| {
                ValueType::Logical(logical.clone())
            }),
            nullable: element.typed.nullable,
        })
    }
}

/// Every value of each pointer of `pairs`, in the order of `pairs`, as a filter would list them.
fn all_by_pointer<'model, Value>(
    pairs: impl Iterator<Item = (&'model JsonPointer, Value)>,
) -> HashMap<&'model JsonPointer, Vec<Value>> {
    let mut found: HashMap<&'model JsonPointer, Vec<Value>> = HashMap::default();
    for (pointer, value) in pairs {
        found.entry(pointer).or_default().push(value);
    }
    found
}

/// The first value of each pointer of `pairs`, as a scan from the start would find it.
fn first_by_pointer<'model, Value>(
    pairs: impl Iterator<Item = (&'model JsonPointer, Value)>,
) -> HashMap<&'model JsonPointer, Value> {
    let mut found = HashMap::default();
    for (pointer, value) in pairs {
        found.entry(pointer).or_insert(value);
    }
    found
}
