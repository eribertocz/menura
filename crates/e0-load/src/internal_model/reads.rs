//! What each element reads, for the propagation of unusability (E0-4.2, E0-4.2a).

use super::ModelInput;
use super::index::ModelIndex;
use super::trees::{compiled, parse};
use super::usability::read_names;
use crate::expressions::ExpressionPlace;
use crate::extensions::Population;
use crate::extensions::additivity::{DeclaredAdditivity, FieldReference};
use crate::extensions::temporal::TemporalDeclaration;
use crate::hashing::HashMap;
use crate::names::Name;
use crate::outline::{DatasetOutline, ModelOutline, RelationshipOutline};
use crate::pointer::JsonPointer;
use crate::structure::CompiledVariant;

/// Every `(reader, read)` pair of `model`: the element at `reader` is unusable when the element
/// at `read` is.
pub(super) fn reads(
    input: &ModelInput<'_, '_>,
    model: &ModelOutline<'_>,
    index: &ModelIndex<'_, '_>,
) -> Vec<(JsonPointer, JsonPointer)> {
    let variants: HashMap<&JsonPointer, CompiledVariant<'_>> = input
        .structure
        .expressions
        .iter()
        .map(|expression| (&expression.pointer, expression.variant))
        .collect();
    let populations = PopulationNodes::new(input);
    let mut additivity: HashMap<&JsonPointer, &DeclaredAdditivity> = HashMap::default();
    for declaration in &input.extensions.additivity {
        additivity
            .entry(&declaration.metric)
            .or_insert(&declaration.additivity);
    }
    let mut pairs = population_reads(input, model);
    for dataset in &model.datasets {
        for field in &dataset.fields {
            pairs.push((field.pointer.clone(), dataset.pointer.clone()));
        }
        for metric in &dataset.metrics {
            pairs.push((metric.pointer.clone(), dataset.pointer.clone()));
            let Some(tree) = variants
                .get(&metric.pointer)
                .and_then(|variant| compiled(*variant, ExpressionPlace::Metric))
            else {
                continue;
            };
            for (qualifier, name) in read_names(&tree).references {
                if qualifier.is_none()
                    && let Some(field) = dataset.field(&name)
                {
                    pairs.push((metric.pointer.clone(), field.pointer.clone()));
                }
            }
        }
    }
    for metric in &model.metrics {
        let tree = variants
            .get(&metric.pointer)
            .and_then(|variant| compiled(*variant, ExpressionPlace::Metric));
        let lookups = (index, &populations, &additivity);
        for read in metric_reads(input, lookups, &metric.pointer, tree.as_ref()) {
            pairs.push((metric.pointer.clone(), read));
        }
    }
    for relationship in &model.relationships {
        for read in relationship_reads(input, index, &populations, relationship) {
            pairs.push((relationship.pointer.clone(), read));
        }
    }
    pairs
}

/// The graph node of every population, by normalized name (POP-4.3).
///
/// A population has no JSON Pointer of its own, because it is written inside the `data`
/// string of its dataset's entry, so its node extends the pointer of that `data` member with
/// its position among the model's populations. The node only joins the dependency graph: it
/// is never listed as an unusable element.
struct PopulationNodes {
    nodes: Vec<PopulationNode>,
}

/// One population in the dependency graph.
struct PopulationNode {
    /// Its name, as declared.
    name: Name,
    /// The JSON Pointer of the dataset that declares it.
    dataset: JsonPointer,
    /// Its graph node.
    node: JsonPointer,
}

impl PopulationNodes {
    fn new(input: &ModelInput<'_, '_>) -> Self {
        let nodes = input
            .extensions
            .populations
            .iter()
            .enumerate()
            .map(|(position, population)| PopulationNode {
                name: Name::declared(&population.name),
                dataset: population.dataset.clone(),
                node: population_node(population, position),
            })
            .collect();
        Self { nodes }
    }

    /// The nodes of the populations of the model named `name`, written as declared; one in a
    /// valid model, where population names are unique (POP-4.3).
    fn named<'nodes>(&'nodes self, name: &str) -> impl Iterator<Item = &'nodes JsonPointer> {
        self.matching(name, None)
    }

    /// The nodes of the populations named `name` that the dataset at `dataset` declares.
    fn named_on<'nodes>(
        &'nodes self,
        name: &str,
        dataset: &'nodes JsonPointer,
    ) -> impl Iterator<Item = &'nodes JsonPointer> {
        self.matching(name, Some(dataset))
    }

    fn matching<'nodes>(
        &'nodes self,
        name: &str,
        dataset: Option<&'nodes JsonPointer>,
    ) -> impl Iterator<Item = &'nodes JsonPointer> {
        let wanted = Name::declared(name);
        self.nodes
            .iter()
            .filter(move |population| population.name == wanted)
            .filter(move |population| dataset.is_none_or(|dataset| population.dataset == *dataset))
            .map(|population| &population.node)
    }
}

/// The graph node of `population`, at `position` among the model's populations.
fn population_node(population: &Population, position: usize) -> JsonPointer {
    population.data.member("populations").item(position)
}

/// The fields every population names: its `entity`, its time fields and the bare names of
/// its `required_when`, each a field of its dataset (POP-4.3, E0-4.2a).
fn population_reads(
    input: &ModelInput<'_, '_>,
    model: &ModelOutline<'_>,
) -> Vec<(JsonPointer, JsonPointer)> {
    let mut pairs = Vec::new();
    for (position, population) in input.extensions.populations.iter().enumerate() {
        let Some(dataset) = model
            .datasets
            .iter()
            .find(|dataset| dataset.pointer == population.dataset)
        else {
            continue;
        };
        let node = population_node(population, position);
        let mut names: Vec<Name> = population
            .named_fields()
            .into_iter()
            .map(Name::declared)
            .collect();
        if let Some(tree) = population
            .required_when
            .as_deref()
            .and_then(|text| parse(text, ExpressionPlace::Extension).ok())
        {
            names.extend(
                read_names(&tree)
                    .references
                    .into_iter()
                    .filter(|(qualifier, _)| qualifier.is_none())
                    .map(|(_, name)| name),
            );
        }
        for name in &names {
            if let Some(field) = dataset.field(name) {
                pairs.push((node.clone(), field.pointer.clone()));
            }
        }
    }
    pairs
}

/// What [`metric_reads`] looks elements up in.
type MetricLookups<'lookup, 'model, 'document> = (
    &'lookup ModelIndex<'model, 'document>,
    &'lookup PopulationNodes,
    &'lookup HashMap<&'lookup JsonPointer, &'lookup DeclaredAdditivity>,
);

/// The fields and metrics the metric at `pointer` reads: its expression, its context base and
/// time fields, the fields of its additivity declaration and the population it names. The
/// lookups are the model index, the population nodes and the additivity declarations by the
/// pointer of their metric.
fn metric_reads(
    input: &ModelInput<'_, '_>,
    (index, populations, additivity): MetricLookups<'_, '_, '_>,
    pointer: &JsonPointer,
    tree: Option<&menura_model::expression::Expression>,
) -> Vec<JsonPointer> {
    let mut read = Vec::new();
    if let Some(tree) = tree {
        let names = read_names(tree);
        for (qualifier, name) in &names.references {
            if let Some(field) = qualifier
                .as_ref()
                .and_then(|dataset| index.field(dataset, name))
            {
                read.push(field.clone());
            }
        }
        read.extend(
            names
                .metrics
                .iter()
                .filter_map(|name| index.metric(name))
                .cloned(),
        );
    }
    let mut fields: Vec<&FieldReference> = Vec::new();
    if let Some(context) = input.context.metric(pointer) {
        read.push(context.base.clone());
        fields.extend(context.modifier.time_dimension());
        fields.extend(context.modifier.removed_fields());
    }
    if let Some(semi) = additivity
        .get(pointer)
        .and_then(|declared| declared.semi_additive())
    {
        fields.push(&semi.over);
        fields.extend(&semi.entity);
        if let Some(population) = &semi.population {
            read.extend(populations.named(population).cloned());
        }
    }
    read.extend(
        fields
            .into_iter()
            .filter_map(|field| index.field(&field.dataset, &field.field))
            .cloned(),
    );
    read
}

/// The datasets a relationship joins and the fields its column lists name; for a temporal
/// relationship, also its `from_time` field and its population, which reads its `valid_from`
/// and `valid_to` fields (VAL-2.20, E0-4.2a).
fn relationship_reads(
    input: &ModelInput<'_, '_>,
    index: &ModelIndex<'_, '_>,
    populations: &PopulationNodes,
    relationship: &RelationshipOutline<'_>,
) -> Vec<JsonPointer> {
    let mut read = Vec::new();
    for (end, columns) in [
        (&relationship.from, &relationship.from_columns),
        (&relationship.to, &relationship.to_columns),
    ] {
        let dataset = end.as_ref().and_then(|end| index.dataset(&end.name));
        let Some(dataset) = dataset else {
            continue;
        };
        read.push(dataset.pointer.clone());
        for column in columns {
            if let Some(field) = dataset.field(&column.name) {
                read.push(field.pointer.clone());
            }
        }
    }
    if let Some(declaration) = input.extensions.temporal_declaration(&relationship.pointer) {
        let [from, to] = [&relationship.from, &relationship.to]
            .map(|end| end.as_ref().and_then(|end| index.dataset(&end.name)));
        read.extend(temporal_reads(populations, from, to, declaration));
    }
    read
}

/// The `from_time` field of `from` and the population of `to` that `declaration` names, each
/// when it resolves: the population is looked up on `to` only (VAL-2.3).
fn temporal_reads(
    populations: &PopulationNodes,
    from: Option<&DatasetOutline<'_>>,
    to: Option<&DatasetOutline<'_>>,
    declaration: &TemporalDeclaration,
) -> Vec<JsonPointer> {
    let mut read = Vec::new();
    if let Some(field) = from.and_then(|from| from.field(&Name::declared(&declaration.from_time))) {
        read.push(field.pointer.clone());
    }
    if let Some(to) = to {
        read.extend(
            populations
                .named_on(&declaration.population, &to.pointer)
                .cloned(),
        );
    }
    read
}
