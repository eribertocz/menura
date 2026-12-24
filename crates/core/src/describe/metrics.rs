//! The `metrics` member of a description (DSC-2, DSC-3.13, DSC-3.14, E3-3.4).

use menura_contracts::Sha256Hash;
use menura_contracts::compare_names;
use menura_contracts::types::descriptions::{DescribedMetric, MetricKind};
use menura_model::internal_model::Metric;

use crate::compile::InternalError;

use super::additivity::additivity;
use super::ai_context::ai_context;
use super::graph::DescribedGraph;
use super::listing::{ListedMetric, Listing};
use super::metadata::{business, id};

/// The listed metrics of `listing`, ordered by reference (DSC-3.4), with the datasets each
/// reaches over `graph`, in the model of `model_hash`.
///
/// # Errors
///
/// An [`InternalError`] when the internal model keeps business metadata of a shape E0 rejects,
/// or a metric whose additivity E0 did not record (DSC-3.13).
pub(super) fn described_metrics(
    listing: &Listing<'_>,
    graph: &DescribedGraph<'_>,
    model_hash: &Sha256Hash,
) -> Result<Vec<DescribedMetric>, InternalError> {
    let mut metrics: Vec<DescribedMetric> = listing
        .metrics
        .iter()
        .map(|listed| described_metric(listed, listing, graph, model_hash))
        .collect::<Result<_, _>>()?;
    metrics.sort_by(|left, right| compare_names(&left.reference, &right.reference));
    Ok(metrics)
}

fn described_metric(
    listed: &ListedMetric<'_>,
    listing: &Listing<'_>,
    graph: &DescribedGraph<'_>,
    model_hash: &Sha256Hash,
) -> Result<DescribedMetric, InternalError> {
    let metric = listed.metric;
    let homes = metric
        .classification
        .as_ref()
        .map(|classification| classification.home_datasets.as_slice())
        .unwrap_or_default();
    Ok(DescribedMetric {
        reference: listed.reference.clone(),
        label: metric.descriptions.label.clone(),
        description: metric.descriptions.description.clone(),
        logical_type: listed.logical_type.clone(),
        kind: kind(metric),
        additivity: Some(additivity(metric, listing)?),
        desired_direction: metric.descriptions.desired_direction,
        reachable_datasets: graph.reached_by_all(homes),
        ai_context: ai_context(&metric.descriptions, &metric.location, model_hash),
        id: id(&metric.descriptions),
        business: business(&metric.descriptions)?,
    })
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
