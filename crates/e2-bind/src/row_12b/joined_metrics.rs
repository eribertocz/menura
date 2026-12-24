//! The last check of row 12b (SQJ-3.4): in a query with a join, no `AGG(…)` reads a metric
//! whose plan is not defined over joins.

use menura_model::expression::{Expression, Reference};
use menura_model::internal_model::{DeclaredAdditivity, InternalModel, Metric};
use menura_representations::bound_query::BoundDimension;
use menura_representations::bound_query::{BoundMetric, BoundMetricKind, MetricPath};
use menura_representations::columns::Columns;

use crate::error::{BindCode, BindDiagnostic};
use crate::names::identifier_name;
use crate::walk::nodes;

/// `EQRY-15` at the first `AGG(…)` in query order, in a query with a join (`joined`), whose
/// metric is semi-additive, a context metric or a window metric, or reads one through
/// `AGG(…)`, derived `inputs` or a context `base`, recursively (SQJ-3.4).
pub(crate) fn check_joined_metrics(
    model: &InternalModel,
    columns: &Columns<BoundDimension, BoundMetric>,
    joined: bool,
) -> Result<(), BindDiagnostic> {
    if !joined {
        return Ok(());
    }
    for metric in columns.metrics() {
        let terms: Vec<MetricPath> = match &metric.kind {
            BoundMetricKind::Reference(path) => vec![path.clone()],
            BoundMetricKind::Inline(formula) => nodes(formula)
                .into_iter()
                .filter_map(|node| match node {
                    Expression::MetricAggregate(reference) => Some(term_path(reference)),
                    _ => None,
                })
                .collect(),
            BoundMetricKind::Grouping(_) => Vec::new(),
        };
        for path in terms {
            if let Some(found) = without_join_plan(model, &path, &mut Vec::new()) {
                return Err(BindDiagnostic::new(
                    BindCode::JoinedMetricWithoutPlan,
                    format!(
                        "the SELECT item `{}` reads the metric `{}`, which is {}; it cannot \
                         be evaluated in a query with a join",
                        metric.output_name.as_str(),
                        found.name.as_str(),
                        kind_of(found)
                    ),
                    &metric.origin,
                ));
            }
        }
    }
    Ok(())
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

/// The first metric whose plan is not defined over joins among `path` and the metrics it
/// reads, depth first; `visited` holds the metrics already read, so a cycle ends.
fn without_join_plan<'model>(
    model: &'model InternalModel,
    path: &MetricPath,
    visited: &mut Vec<MetricPath>,
) -> Option<&'model Metric> {
    if visited.contains(path) {
        return None;
    }
    visited.push(path.clone());
    let metric = find(model, path)?;
    if !kind_of(metric).is_empty() {
        return Some(metric);
    }
    let expression = metric.expression.as_ref()?;
    nodes(expression)
        .into_iter()
        .filter_map(|node| match node {
            Expression::MetricAggregate(reference) => Some(term_path(reference)),
            _ => None,
        })
        .find_map(|input| without_join_plan(model, &input, visited))
}

/// What makes `metric` undefined over joins, for the message; empty when nothing does.
fn kind_of(metric: &Metric) -> &'static str {
    if matches!(
        metric.declared_additivity,
        Some(DeclaredAdditivity::SemiAdditive(_))
    ) {
        "semi-additive"
    } else if metric.context.is_some() {
        "a context metric"
    } else if metric.window.is_some() {
        "a window metric"
    } else {
        ""
    }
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
