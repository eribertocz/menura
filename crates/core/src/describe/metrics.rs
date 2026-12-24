//! The `metrics` member of a description (DSC-2, E3-3.4).

use menura_contracts::Sha256Hash;
use menura_contracts::compare_names;
use menura_contracts::types::descriptions::{DescribedMetric, MetricKind};
use menura_model::internal_model::Metric;

use crate::compile::InternalError;

use super::ai_context::ai_context;
use super::graph::DescribedGraph;
use super::listing::{ListedMetric, Listing};
use super::metadata::{business, id};

/// The listed metrics of `listing`, ordered by reference (DSC-3.4), with the datasets each
/// reaches over `graph`, in the model of `model_hash`.
///
/// # Errors
///
/// An [`InternalError`] when the internal model keeps business metadata of a shape E0 rejects.
pub(super) fn described_metrics(
    listing: &Listing<'_>,
    graph: &DescribedGraph<'_>,
    model_hash: &Sha256Hash,
) -> Result<Vec<DescribedMetric>, InternalError> {
    let mut metrics: Vec<DescribedMetric> = listing
        .metrics
        .iter()
        .map(|listed| described_metric(listed, graph, model_hash))
        .collect::<Result<_, _>>()?;
    metrics.sort_by(|left, right| compare_names(&left.reference, &right.reference));
    Ok(metrics)
}

fn described_metric(
    listed: &ListedMetric<'_>,
    graph: &DescribedGraph<'_>,
    model_hash: &Sha256Hash,
) -> Result<DescribedMetric, InternalError> {
    let metric = listed.metric;
    let homes = metric
        .classification
        .as_ref()
        .map(|classification| classification.home_datasets.as_slice())
        .unwrap_or_default();
    let mut described = DescribedMetric::new(
        listed.reference.clone(),
        listed.logical_type.clone(),
        kind(metric),
        graph.reached_by_all(homes),
    );
    described.label.clone_from(&metric.descriptions.label);
    described
        .description
        .clone_from(&metric.descriptions.description);
    described.ai_context = ai_context(&metric.descriptions, &metric.location, model_hash);
    described.id = id(&metric.descriptions);
    described.business = business(&metric.descriptions)?;
    Ok(described)
}

/// `derived` for a metric of the derived-metric extension, `context` for one of the context or
/// window extension, the kind of every modified metric (WIN-8.1.4), `base` otherwise.
pub(crate) fn kind(metric: &Metric) -> MetricKind {
    if metric.derived.is_some() {
        MetricKind::Derived
    } else if metric.context.is_some() || metric.window.is_some() {
        MetricKind::Context
    } else {
        MetricKind::Base
    }
}
