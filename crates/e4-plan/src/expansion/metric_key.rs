//! How the expansion names a metric, finds it in the model, and recognizes a derived one
//! (DER-2.1, DER-3.1, DER-5.1.2).

use menura_model::expression::{Expression, Reference};
use menura_model::internal_model::{InternalModel, Metric, NormalizedName};
use menura_representations::bound_query::MetricPath;
use menura_representations::logical_plan::DerivedFormula;

use crate::columns::field_name;
use crate::rewrite::rewrite;

/// A metric as a query or an `AGG(…)` term names it: of the semantic model when `dataset` is
/// `None`, of `dataset` otherwise (DER-5.1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MetricKey {
    pub(super) dataset: Option<NormalizedName>,
    pub(super) metric: NormalizedName,
}

impl MetricKey {
    /// The key of the metric at `path`.
    pub(super) fn of_path(path: &MetricPath) -> Self {
        match path {
            MetricPath::SemanticModel(metric) => Self {
                dataset: None,
                metric: metric.clone(),
            },
            MetricPath::Dataset { dataset, metric } => Self {
                dataset: Some(dataset.clone()),
                metric: metric.clone(),
            },
        }
    }

    /// The key of the metric an `AGG(…)` term reads.
    pub(super) fn of_term(reference: &Reference) -> Self {
        Self {
            dataset: reference.qualifier.as_ref().map(field_name),
            metric: field_name(&reference.name),
        }
    }

    /// The path of the metric the key names.
    pub(super) fn path(&self) -> MetricPath {
        match &self.dataset {
            None => MetricPath::SemanticModel(self.metric.clone()),
            Some(dataset) => MetricPath::Dataset {
                dataset: dataset.clone(),
                metric: self.metric.clone(),
            },
        }
    }
}

/// The derived formula of `metric`: its name and `on_division_by_zero`, when it is a derived
/// metric that declares one (DER-3.1). A development-format metric that reads dataset metrics
/// declares none, and its divisions follow E0F-6.1.
pub(super) fn derived_formula(metric: &Metric) -> Option<DerivedFormula> {
    let rule = metric.derived.as_ref()?.on_division_by_zero?;
    Some(DerivedFormula {
        metric: metric.name.clone(),
        on_division_by_zero: rule,
    })
}

/// Whether `expression` reads another metric with `AGG(…)`: the formula of a derived metric.
pub(super) fn is_derived(expression: &Expression) -> bool {
    let mut found = false;
    let visited: Result<Expression, std::convert::Infallible> = rewrite(expression, &mut |node| {
        found |= matches!(node, Expression::MetricAggregate(_));
        Ok(None)
    });
    drop(visited);
    found
}

/// The metric `key` names in `model`.
pub(super) fn find<'model>(
    key: &MetricKey,
    model: &'model InternalModel,
) -> Option<&'model Metric> {
    match &key.dataset {
        None => model.metric(&key.metric),
        Some(dataset) => model
            .dataset(dataset)?
            .metrics
            .iter()
            .find(|candidate| candidate.name == key.metric),
    }
}
