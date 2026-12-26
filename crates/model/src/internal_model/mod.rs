//! The immutable internal model built by E0.h (E0H-1, E0H-2): everything E1–E6 and `describe`
//! need, so no later stage reads the model document (E0H-1.2).
//!
//! These types hold data only (S9); E0.h assembles them and computes the hashes. Every
//! collection of named elements is ordered by normalized name (E0H-1.4), every element keeps
//! its source location (E0H-1.5), and expressions are normalized trees (E0H-1.3).

mod check;
mod common;
mod dataset;
mod declared_names;
mod diagnostics;
mod metric;
mod ordering;
mod relationship;
mod security;
mod summary;
mod validity;

pub use check::{CheckKind, RecordedCheck};
pub use common::{
    Descriptions, DiagnosticCode, FieldPath, NormalizedName, SourceLocation, TypedValue, ValueType,
};
pub use dataset::{Dataset, Field, PartialPeriod, Population, PopulationMode};
pub use declared_names::{DeclaredName, DeclaredNames};
pub use diagnostics::{ElementKind, RowAccessCause, RowAccessCut, UnusableElement, Warning};
pub use metric::{
    Additivity, Component, ContextMetric, ContextModifier, DeclaredAdditivity,
    DecomposabilityClass, DerivedMetric, DivisionByZero, Metric, MetricClassification,
    MissingHandling, NullHandling, RemovedDimensions, Selection, SemiAdditive, SnapshotAggregation,
    StaleHandling, UnexpectedHandling, WindowFrame, WindowMetric,
};
pub use relationship::{
    DatasetPair, GraphDatasetIndex, GraphEdge, PathCount, Reachability, Relationship,
    RelationshipGraph, TemporalJoin, TemporalRange,
};
pub use security::{
    AccessMode, AttributeType, DatasetAccess, FieldRestriction, RoleName, RowPolicies, RowPolicy,
    ScalarType, SecurityAttribute, SecurityContext,
};
pub use summary::{Summary, SummaryDimension, SummaryMeasure};
pub use validity::{OpenEnd, OpenEndTimestamp, ValidToBound};

use menura_contracts::Sha256Hash;

/// The parts of an internal model, before it is sealed with its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelParts {
    /// The name of the semantic model.
    pub name: NormalizedName,
    /// The `description` and `ai_context` of the semantic model.
    pub descriptions: Descriptions,
    /// The datasets, ordered by name.
    pub datasets: Vec<Dataset>,
    /// The relationships, usable or not, ordered by name.
    pub relationships: Vec<Relationship>,
    /// The graph of the usable relationships (E0H-2.3).
    pub graph: RelationshipGraph,
    /// The metrics of the semantic model, ordered by name.
    pub metrics: Vec<Metric>,
    /// The `security_context`, when the model has one.
    pub security_context: Option<SecurityContext>,
    /// The summaries, ordered by summary dataset name.
    pub summaries: Vec<Summary>,
    /// The recorded integrity checks, ordered by `check_id` (E0H-4.3).
    pub checks: Vec<RecordedCheck>,
    /// The unusable elements, ordered by kind then by qualified name (E0H-1.4).
    pub unusable: Vec<UnusableElement>,
    /// Every load warning of E0, in report order (E0-4.3).
    pub warnings: Vec<Warning>,
}

/// The internal model: immutable once built (E0H-1.1). A new model is a new value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalModel {
    parts: ModelParts,
    hash: Sha256Hash,
    declared_names: DeclaredNames,
}

impl InternalModel {
    /// Seals `parts` with `hash`, the model hash computed over them (E0H-3.2). Every collection of
    /// named elements is put in the order of E0H-1.4 here, so that every model holds it, whoever
    /// built its parts: the datasets, relationships and metrics, and the fields, metrics and
    /// populations of each dataset by name (its row policies are ordered by their own type,
    /// [`RowPolicies`]), the summaries by summary dataset name, the unusable elements by kind, then
    /// by qualified name. Parts already in that order, as E0.h builds them, are kept as they are.
    #[must_use]
    pub fn new(parts: ModelParts, hash: Sha256Hash) -> Self {
        Self {
            parts: ordering::ordered(parts),
            hash,
            declared_names: DeclaredNames::default(),
        }
    }

    /// The same model with `names`, the declared name of each element (E0D-1.4). They are not
    /// part of the model hash, which `hash` keeps.
    #[must_use]
    pub fn with_declared_names(self, names: DeclaredNames) -> Self {
        Self {
            declared_names: names,
            ..self
        }
    }

    /// The declared name of each element, as the model spells it (E0D-1.4, QRY-8.3).
    #[must_use]
    pub fn declared_names(&self) -> &DeclaredNames {
        &self.declared_names
    }

    /// The model hash (E0H-3.2, MDL-3.1).
    #[must_use]
    pub fn hash(&self) -> &Sha256Hash {
        &self.hash
    }

    /// Every part of the model, read-only.
    #[must_use]
    pub fn parts(&self) -> &ModelParts {
        &self.parts
    }

    /// The dataset named `name`.
    #[must_use]
    pub fn dataset(&self, name: &NormalizedName) -> Option<&Dataset> {
        find(&self.parts.datasets, name, |dataset| &dataset.name)
    }

    /// The metric of the semantic model named `name`.
    #[must_use]
    pub fn metric(&self, name: &NormalizedName) -> Option<&Metric> {
        find(&self.parts.metrics, name, |metric| &metric.name)
    }

    /// The relationship named `name`.
    #[must_use]
    pub fn relationship(&self, name: &NormalizedName) -> Option<&Relationship> {
        find(&self.parts.relationships, name, |relationship| {
            &relationship.name
        })
    }

    /// The `from_time` of the temporal `relationship` and the range of its `validity`
    /// population (VAL-2.3); `None` for a plain relationship, or when its population is not a
    /// `validity` population of its `to` dataset, which E0 reports (`E0C-68`).
    #[must_use]
    pub fn temporal_range<'model>(
        &'model self,
        relationship: &'model Relationship,
    ) -> Option<TemporalRange<'model>> {
        let temporal = relationship.temporal.as_ref()?;
        let population = self
            .dataset(&relationship.to)?
            .populations
            .iter()
            .find(|population| population.name == temporal.population)?;
        match &population.mode {
            PopulationMode::Validity {
                valid_from,
                valid_to,
                valid_to_bound,
                open_end,
                ..
            } => Some(TemporalRange {
                from_time: &temporal.from_time,
                population: &temporal.population,
                valid_from,
                valid_to,
                valid_to_bound: *valid_to_bound,
                open_end: open_end.as_ref(),
            }),
            PopulationMode::Periodic { .. } => None,
        }
    }
}

impl Dataset {
    /// The field named `name`.
    #[must_use]
    pub fn field(&self, name: &NormalizedName) -> Option<&Field> {
        find(&self.fields, name, |field| &field.name)
    }
}

/// The element named `name` of `elements`, which are ordered by name.
fn find<'model, Element>(
    elements: &'model [Element],
    name: &NormalizedName,
    name_of: impl Fn(&Element) -> &NormalizedName,
) -> Option<&'model Element> {
    elements
        .binary_search_by(|element| name_of(element).cmp(name))
        .ok()
        .and_then(|index| elements.get(index))
}
