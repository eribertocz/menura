//! The last check of row 12b (SQJ-3.4, SQJ-3.6): in a query with a join, every semi-additive
//! metric an `AGG(…)` reads is one whose plan is defined over the joins of `FROM`.

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{Expression, Reference};
use menura_model::internal_model::{
    DeclaredAdditivity, FieldPath, InternalModel, Metric, MissingHandling, NormalizedName,
    SemiAdditive, ValueType,
};
use menura_representations::bound_query::BoundDimension;
use menura_representations::bound_query::{BoundJoins, BoundMetric, BoundMetricKind, MetricPath};
use menura_representations::columns::Columns;

use crate::error::{BindCode, BindDiagnostic};
use crate::names::identifier_name;
use crate::walk::nodes;

/// `EQRY-15` at the first `AGG(…)` in query order, in a query whose relations and joins are
/// `joins`, that reads a semi-additive metric SQJ-3.6 does not admit, itself or through
/// `AGG(…)`, derived `inputs` or a context `base`, recursively (SQJ-3.4). Context and window
/// metrics are admitted without condition (SQJ-3.6). A query without a join is never checked.
pub(crate) fn check_joined_metrics(
    model: &InternalModel,
    columns: &Columns<BoundDimension, BoundMetric>,
    joins: Option<&BoundJoins>,
) -> Result<(), BindDiagnostic> {
    let Some(joins) = joins else {
        return Ok(());
    };
    for (position, metric) in columns.metrics().enumerate() {
        let relations = joins
            .metric_relations
            .get(position)
            .map_or(&[][..], Vec::as_slice);
        for (path, relation) in terms(&metric.kind).into_iter().zip(relations) {
            let Some(dataset) = joins.relations.get(*relation).map(|found| &found.dataset) else {
                continue;
            };
            if let Some((found, failure)) = not_admitted(model, &path, dataset, &mut Vec::new()) {
                return Err(BindDiagnostic::new(
                    BindCode::JoinedMetricWithoutPlan,
                    format!(
                        "the SELECT item `{}` reads the semi-additive metric `{}`, {}; it \
                         cannot be evaluated in a query with a join",
                        metric.output_name.as_str(),
                        found.name.as_str(),
                        failure.text()
                    ),
                    &metric.origin,
                ));
            }
        }
    }
    Ok(())
}

/// The condition of SQJ-3.6 a semi-additive metric fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    /// Condition (1): its `over` or an `entity` item is not a field of the measured instance's
    /// own dataset.
    OtherDataset,
    /// Condition (2): it has a time `over` and a `missing` other than `exclude`.
    MissingNotExclude,
}

impl Failure {
    /// The condition, as the message names it.
    fn text(self) -> &'static str {
        match self {
            Self::OtherDataset => {
                "whose `over` or `entity` is not a field of the dataset of the relation it is \
                 read through"
            }
            Self::MissingNotExclude => {
                "which has a time `over` and a `missing` other than `exclude`"
            }
        }
    }
}

/// The metric of each `AGG(…)` term of `kind`, in written order: the one reference of a metric
/// that is a reference, the terms of an inline formula.
fn terms(kind: &BoundMetricKind) -> Vec<MetricPath> {
    match kind {
        BoundMetricKind::Reference(path) => vec![path.clone()],
        BoundMetricKind::Inline(formula) => aggregate_terms(formula),
        BoundMetricKind::Grouping(_) => Vec::new(),
    }
}

/// The metric each `AGG(…)` term of `expression` names, in written order.
fn aggregate_terms(expression: &Expression) -> Vec<MetricPath> {
    nodes(expression)
        .into_iter()
        .filter_map(|node| match node {
            Expression::MetricAggregate(reference) => Some(term_path(reference)),
            _ => None,
        })
        .collect()
}

/// The path of the metric an `AGG(…)` term of a bound expression names: a dataset metric
/// as `"DATASET"."METRIC"`, a metric of the semantic model as `"METRIC"`.
fn term_path(reference: &Reference) -> MetricPath {
    let metric = identifier_name(&reference.name);
    match &reference.qualifier {
        Some(dataset) => MetricPath::Dataset {
            dataset: identifier_name(dataset),
            metric,
        },
        None => MetricPath::SemanticModel(metric),
    }
}

/// The first semi-additive metric that SQJ-3.6 does not admit when read through a relation of
/// `dataset`, among `path` and the metrics it reads, depth first, with the condition it fails;
/// `visited` holds the metrics already read, so a cycle ends.
fn not_admitted<'model>(
    model: &'model InternalModel,
    path: &MetricPath,
    dataset: &NormalizedName,
    visited: &mut Vec<MetricPath>,
) -> Option<(&'model Metric, Failure)> {
    if visited.contains(path) {
        return None;
    }
    visited.push(path.clone());
    let metric = find(model, path)?;
    if let Some(DeclaredAdditivity::SemiAdditive(declaration)) = &metric.declared_additivity
        && let Some(failure) = failed_condition(model, declaration, dataset)
    {
        return Some((metric, failure));
    }
    let expression = metric.expression.as_ref()?;
    aggregate_terms(expression)
        .into_iter()
        .find_map(|input| not_admitted(model, &input, dataset, visited))
}

/// The condition of SQJ-3.6 that the semi-additive `declaration`, read through a relation of
/// `dataset`, fails; `None` when it meets both.
fn failed_condition(
    model: &InternalModel,
    declaration: &SemiAdditive,
    dataset: &NormalizedName,
) -> Option<Failure> {
    let own = std::iter::once(&declaration.over)
        .chain(&declaration.entity)
        .all(|field| &field.dataset == dataset);
    if !own {
        return Some(Failure::OtherDataset);
    }
    let excluded = matches!(declaration.missing, Some(MissingHandling::Exclude));
    (is_time(model, &declaration.over) && !excluded).then_some(Failure::MissingNotExclude)
}

/// Whether E0.f types `field` as a `date` or a `timestamp`: a time `over` (ADD-5.1.5).
fn is_time(model: &InternalModel, field: &FieldPath) -> bool {
    model
        .dataset(&field.dataset)
        .and_then(|dataset| dataset.field(&field.field))
        .and_then(|field| field.typed.as_ref())
        .is_some_and(|typed| {
            matches!(
                typed.value_type,
                ValueType::Logical(LogicalType::Date | LogicalType::Timestamp { .. })
            )
        })
}

/// The metric `path` names.
fn find<'model>(model: &'model InternalModel, path: &MetricPath) -> Option<&'model Metric> {
    match path {
        MetricPath::SemanticModel(name) => model.metric(name),
        MetricPath::Dataset { dataset, metric } => model
            .dataset(dataset)?
            .metrics
            .iter()
            .find(|candidate| &candidate.name == metric),
    }
}
