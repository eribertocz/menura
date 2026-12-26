//! The registry of the context queries of one query (E4-8.2, E4-8.8): it finds each context
//! or window query as the expansion of the metrics meets it, and shares one between the context
//! metrics with the same base and normalized modifier.

use std::collections::BTreeSet;
use std::num::NonZeroU64;

use menura_contracts::types::common::Grain;
use menura_model::internal_model::{
    ContextModifier, FieldPath, InternalModel, Metric, NormalizedName, RemovedDimensions,
};
use menura_representations::bound_query::{
    BoundDimension, BoundDimensionKind, BoundJoins, BoundMetric, BoundMetricKind, BoundQuery,
    BoundQueryParts, MetricPath,
};
use menura_representations::columns::Columns;
use menura_representations::logical_plan::PeriodShift;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;

use super::{ContextKey, ContextQuery, NormalizedModifier, ShiftedTime, TimeKey};
use crate::context_time::{QueryTime, query_time};
use crate::error::InvariantViolation;
use crate::to_date::to_date_plan;
use crate::window::window_plan;

/// The context queries of one query, in the order of E4-8.8, as the expansion of its metrics
/// finds them.
pub(crate) struct ContextRegistry<'query> {
    query: &'query BoundQuery,
    model: &'query InternalModel,
    found: Vec<ContextQuery>,
}

impl<'query> ContextRegistry<'query> {
    /// A registry with no context query yet, for the metrics of `query` over `model`.
    pub(crate) fn new(query: &'query BoundQuery, model: &'query InternalModel) -> Self {
        Self {
            query,
            model,
            found: Vec::new(),
        }
    }

    /// The context queries found, in the order of E4-8.8.
    pub(crate) fn into_queries(self) -> Vec<ContextQuery> {
        self.found
    }

    /// The position of the context query of `metric`, a context metric over `base` read by the
    /// query metric written at `origin`, in a query with a join through the relation at
    /// `relation` of `FROM`: the one an earlier context metric with the same base and
    /// normalized modifier, read through the same relation, needs, or a new one after the
    /// others (E4-8.2, E4-8.8, SQJ-5.9).
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::ContextMetric`] for a metric with neither the context nor the
    /// window extension.
    pub(crate) fn register(
        &mut self,
        metric: &Metric,
        base: MetricPath,
        origin: &QueryLocation,
        relation: Option<usize>,
    ) -> Result<usize, InvariantViolation> {
        let modifier = match (&metric.context, &metric.window) {
            (Some(context), _) => self.normalized(&context.modifier),
            (None, Some(window)) => NormalizedModifier::Window {
                time_dimension: window.time_dimension.clone(),
                frame: window.frame,
            },
            (None, None) => return Err(InvariantViolation::ContextMetric),
        };
        let key = ContextKey {
            base,
            modifier,
            relation,
        };
        if let Some(position) = self.found.iter().position(|found| found.key == key) {
            return Ok(position);
        }
        let (kept, time, without_range) = self.shape(&key.modifier);
        let shape = ContextShape {
            kept: &kept,
            without_range,
            relation,
        };
        let query = self.context_query(&key.base, &shape, origin);
        self.found.push(ContextQuery {
            query,
            metric: metric.name.clone(),
            location: metric.location.clone(),
            kept,
            time,
            reader: origin.clone(),
            key,
        });
        Ok(self.found.len().saturating_sub(1))
    }

    /// What the context or window query of `modifier` keeps: the positions of the query
    /// dimensions it keeps, the time key of its branches, and the time dimension whose
    /// `date_range` it drops (E4-8.3 to E4-8.5, WIN-6.1).
    fn shape<'modifier>(
        &self,
        modifier: &'modifier NormalizedModifier,
    ) -> (Vec<usize>, Option<TimeKey>, Option<&'modifier FieldPath>) {
        let all: Vec<usize> = (0..self.query.columns().dimensions().count()).collect();
        match modifier {
            NormalizedModifier::ShareOfTotal(kept) => (kept.clone(), None, None),
            NormalizedModifier::PeriodToDate {
                time_dimension,
                grain,
            } => (
                all,
                Some(
                    to_date_plan(self.query, self.model, time_dimension, *grain)
                        .map_or(TimeKey::Missing, TimeKey::Found),
                ),
                Some(time_dimension),
            ),
            NormalizedModifier::PriorPeriod {
                time_dimension,
                grain,
                offset,
            } => (
                all,
                Some(self.shifted_time(time_dimension, *grain, *offset)),
                None,
            ),
            NormalizedModifier::Window {
                time_dimension,
                frame,
            } => (
                all,
                Some(
                    window_plan(self.query, self.model, time_dimension, *frame)
                        .map_or(TimeKey::NoWindowKey, TimeKey::Windowed),
                ),
                Some(time_dimension),
            ),
        }
    }

    /// `modifier` normalized as E4-8.2 compares it.
    fn normalized(&self, modifier: &ContextModifier) -> NormalizedModifier {
        match modifier {
            ContextModifier::ShareOfTotal(removed) => {
                NormalizedModifier::ShareOfTotal(self.kept(removed))
            }
            ContextModifier::PeriodToDate {
                time_dimension,
                grain,
            } => NormalizedModifier::PeriodToDate {
                time_dimension: time_dimension.clone(),
                grain: *grain,
            },
            ContextModifier::PriorPeriod {
                time_dimension,
                grain,
                offset,
            } => NormalizedModifier::PriorPeriod {
                time_dimension: time_dimension.clone(),
                grain: *grain,
                offset: *offset,
            },
        }
    }

    /// The time key of a `prior_period` on `time_dimension` shifted by `offset` units of
    /// `grain` (E4-8.4, E4-8.6); missing when the query has none.
    fn shifted_time(
        &self,
        time_dimension: &FieldPath,
        grain: Grain,
        offset: NonZeroU64,
    ) -> TimeKey {
        query_time(self.query, self.model, time_dimension, grain).map_or(
            TimeKey::Missing,
            |QueryTime {
                 position,
                 grain: query_grain,
             }| {
                TimeKey::Shifted(ShiftedTime {
                    position,
                    shift: PeriodShift {
                        query_grain,
                        grain,
                        offset,
                    },
                })
            },
        )
    }

    /// The positions of the query dimensions that a `share_of_total` with the `remove` value
    /// `removed` keeps: none for `all`, otherwise every dimension that is not a field it
    /// names; a `remove` field that is not a query dimension has no effect (E4-8.3, CTX-3a.5).
    fn kept(&self, removed: &RemovedDimensions) -> Vec<usize> {
        let RemovedDimensions::Fields(fields) = removed else {
            return Vec::new();
        };
        let fields: BTreeSet<&FieldPath> = fields.iter().collect();
        self.query
            .columns()
            .dimensions()
            .enumerate()
            .filter(|(_, dimension)| {
                dimension_field(dimension).is_none_or(|field| !fields.contains(field))
            })
            .map(|(position, _)| position)
            .collect()
    }

    /// The bound query of a context query over `base` of `shape`: the query dimensions it
    /// keeps, the query's filters, `paths` and authorization unchanged, no `order_by` and no
    /// `limit`, and its `date_range` unless it is on the time dimension it drops (E4-8.2,
    /// E4-8.3, E4-8.5). In a query with a join, it has the same `FROM` clause, joins, `ON`
    /// conditions and `WHERE`, its metric read through the relation of `shape` (SQJ-5.9). Its
    /// metric is written where the query metric that reads the context metric is, at
    /// `origin`.
    fn context_query(
        &self,
        base: &MetricPath,
        shape: &ContextShape<'_>,
        origin: &QueryLocation,
    ) -> BoundQuery {
        let ContextShape {
            kept,
            without_range,
            relation,
        } = *shape;
        let dimensions: Vec<BoundDimension> = self
            .query
            .columns()
            .dimensions()
            .enumerate()
            .filter(|(position, _)| kept.contains(position))
            .map(|(_, dimension)| dimension.clone())
            .collect();
        let metric = BoundMetric {
            kind: BoundMetricKind::Reference(base.clone()),
            output_name: OutputName::new(metric_name(base).as_str()),
            origin: origin.clone(),
        };
        let parts = BoundQueryParts {
            filters: self.query.filters().to_vec(),
            date_range: self
                .query
                .date_range()
                .filter(|range| Some(&range.field) != without_range)
                .cloned(),
            paths: self.query.paths().to_vec(),
            order: Vec::new(),
            limit: None,
            rankings: Vec::new(),
            joins: self
                .query
                .joins()
                .map(|joins| context_joins(joins, kept, relation)),
            authorization: self.query.authorization().to_vec(),
            subgraph: self.query.subgraph().clone(),
            grouping: None,
        };
        BoundQuery::new(
            Columns::dimensions_then_metrics(dimensions, vec![metric]),
            self.query.time().clone(),
            parts,
        )
    }
}

/// What a context query keeps of its query: the positions of the query dimensions it keeps,
/// the time dimension whose `date_range` it drops, and in a query with a join the relation its
/// metric is read through.
#[derive(Debug, Clone, Copy)]
struct ContextShape<'shape> {
    kept: &'shape [usize],
    without_range: Option<&'shape FieldPath>,
    relation: Option<usize>,
}

/// The relations and joins of the context query of a query with a join, whose relations and
/// joins are `joins`: the same `FROM` clause, joins, `ON` conditions and `WHERE`, the query
/// dimensions at `kept`, and one metric of one `AGG(…)` term read through the relation at
/// `relation` (SQJ-5.9).
fn context_joins(joins: &BoundJoins, kept: &[usize], relation: Option<usize>) -> BoundJoins {
    BoundJoins {
        dimensions: joins
            .dimensions
            .iter()
            .enumerate()
            .filter(|(position, _)| kept.contains(position))
            .map(|(_, dimension)| dimension.clone())
            .collect(),
        metric_relations: vec![relation.into_iter().collect()],
        ..joins.clone()
    }
}

/// The field a dimension reads, when it is a field dimension.
fn dimension_field(dimension: &BoundDimension) -> Option<&FieldPath> {
    match &dimension.kind {
        BoundDimensionKind::Field { field, .. } => Some(field),
        BoundDimensionKind::Expression { .. } => None,
    }
}

/// The name of the metric at `path`.
fn metric_name(path: &MetricPath) -> &NormalizedName {
    match path {
        MetricPath::SemanticModel(name) | MetricPath::Dataset { metric: name, .. } => name,
    }
}
