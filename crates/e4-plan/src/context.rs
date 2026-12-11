//! Context queries (E4-8.2): the bound query of each context query, found in the order of
//! E4-8.8 and shared by the context metrics with the same base and normalized modifier.
//!
//! A context query is planned by E3, E4 and E5 like a query (E4-8.2). E4 builds its bound
//! query here, the caller resolves its branches with E3, and [`crate::build_plan_with_contexts`]
//! plans it and attaches it to the result rows with a `Lookup` (E4-8.7).

use std::collections::BTreeSet;
use std::num::NonZeroU64;

use menura_contracts::types::common::Grain;
use menura_model::internal_model::{
    ContextModifier, FieldPath, InternalModel, Metric, NormalizedName, RemovedDimensions,
    SourceLocation, WindowFrame,
};
use menura_representations::bound_query::{
    BoundDimension, BoundDimensionKind, BoundMetric, BoundMetricKind, BoundQuery, BoundQueryParts,
    MetricPath,
};
use menura_representations::columns::Columns;
use menura_representations::logical_plan::PeriodShift;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::paths::Branches;

use crate::context_time::{QueryTime, query_time};
use crate::error::InvariantViolation;
use crate::query_filter::RangeShift;
use crate::to_date::{ToDatePlan, to_date_plan};
use crate::window::{WindowPlan, window_plan};

/// One context query of a query (E4-8.2), or one window query (WIN-6.1), which is planned the
/// same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextQuery {
    /// The bound query Q<sub>C</sub>: the query with the base as its only metric, without
    /// `order_by` or `limit`, changed for the modifier (E4-8.3).
    query: BoundQuery,
    /// What makes two context metrics share it (E4-8.2).
    key: ContextKey,
    /// The first context metric that needs it (E4-8.8).
    metric: NormalizedName,
    /// Where that metric is written: the origin of its `Lookup` (E6-4.12).
    location: SourceLocation,
    /// The positions, among the query's dimensions, of the dimensions it keeps, in order:
    /// its dimension `i` is the query dimension `kept[i]` (E4-8.3).
    kept: Vec<usize>,
    /// For `period_to_date`, `prior_period` and a window, the time key of its branches (E4-8.4
    /// to E4-8.6, WIN-5).
    time: Option<TimeKey>,
    /// Where the query metric that reads the first context metric is written.
    reader: QueryLocation,
}

impl ContextQuery {
    /// The bound query of the context query, which E3 resolves like a query (E4-8.2).
    #[must_use]
    pub fn query(&self) -> &BoundQuery {
        &self.query
    }

    /// Takes the `paths` entry written at `origin` out of the context query, so that it keeps
    /// only the query's entries its own branches use (E4-8.2). Returns whether it had one.
    pub fn without_path(&mut self, origin: &QueryLocation) -> bool {
        let paths = self.query.paths();
        let Some(position) = paths.iter().position(|path| path.origin() == origin) else {
            return false;
        };
        let mut kept = paths.to_vec();
        kept.remove(position);
        let parts = BoundQueryParts {
            filters: self.query.filters().to_vec(),
            date_range: self.query.date_range().cloned(),
            paths: kept,
            order: Vec::new(),
            limit: None,
            rankings: Vec::new(),
            authorization: self.query.authorization().to_vec(),
            subgraph: self.query.subgraph().clone(),
        };
        self.query = BoundQuery::new(
            self.query.columns().clone(),
            self.query.time().clone(),
            parts,
        );
        true
    }

    /// Whether `other` is this context query, its `paths` aside: the same base, normalized
    /// modifier and first context metric.
    pub(crate) fn is_same_context(&self, other: &ContextQuery) -> bool {
        self.key == other.key && self.metric == other.metric && self.kept == other.kept
    }

    /// The first context metric that needs it, in the order of E4-8.8.
    pub(crate) fn metric(&self) -> &NormalizedName {
        &self.metric
    }

    /// Where the first context metric that needs it is written.
    pub(crate) fn location(&self) -> &SourceLocation {
        &self.location
    }

    /// The positions of the query dimensions it keeps, in its dimension order.
    pub(crate) fn kept(&self) -> &[usize] {
        &self.kept
    }

    /// The modifier type, as `reason` names it (PLN-7.3), or the window type of a window
    /// query (WIN-6.5).
    pub(crate) fn modifier_type(&self) -> &'static str {
        match &self.key.modifier {
            NormalizedModifier::ShareOfTotal(_) => "share_of_total",
            NormalizedModifier::PeriodToDate { .. } => "period_to_date",
            NormalizedModifier::PriorPeriod { .. } => "prior_period",
            NormalizedModifier::Window {
                frame: WindowFrame::Cumulative,
                ..
            } => "cumulative",
            NormalizedModifier::Window {
                frame: WindowFrame::Trailing { .. },
                ..
            } => "trailing",
        }
    }

    /// For a `trailing` window query, its `periods` and `grain`, as `reason` names them
    /// (WIN-6.5); `None` otherwise.
    pub(crate) fn trailing_extent(&self) -> Option<String> {
        match &self.key.modifier {
            NormalizedModifier::Window {
                frame: WindowFrame::Trailing { periods, grain },
                ..
            } => Some(format!("{periods} periods of grain {}", grain_name(*grain))),
            _ => None,
        }
    }

    /// Whether it is a window query (WIN-6.1) rather than a context query.
    pub(crate) fn is_window(&self) -> bool {
        matches!(self.key.modifier, NormalizedModifier::Window { .. })
    }

    /// For `period_to_date`, the `ToDate` of its branches, or `Err` with the location of
    /// `E4-02` (E4-8.6); `Ok(None)` for another modifier.
    /// It is `Err` for a `prior_period` without a time key too, so that both modifiers report
    /// `E4-02` at the same point.
    pub(crate) fn to_date(&self) -> Result<Option<&ToDatePlan>, &QueryLocation> {
        match &self.time {
            None | Some(TimeKey::Shifted(_) | TimeKey::Windowed(_) | TimeKey::NoWindowKey) => {
                Ok(None)
            }
            Some(TimeKey::Found(plan)) => Ok(Some(plan)),
            Some(TimeKey::Missing) => Err(&self.reader),
        }
    }

    /// For a window query, the `Window` of its branches, or `Err` with the location of
    /// `E4-04` (WIN-5.2, WIN-5.4); `Ok(None)` for a context query.
    pub(crate) fn window(&self) -> Result<Option<&WindowPlan>, &QueryLocation> {
        match &self.time {
            Some(TimeKey::Windowed(plan)) => Ok(Some(plan)),
            Some(TimeKey::NoWindowKey) => Err(&self.reader),
            _ => Ok(None),
        }
    }

    /// For `prior_period`, the time key and the shift of its periods (E4-8.4).
    pub(crate) fn shifted_time(&self) -> Option<ShiftedTime> {
        match &self.time {
            Some(TimeKey::Shifted(time)) => Some(*time),
            _ => None,
        }
    }

    /// For `prior_period`, the shift of a `date_range` on its `time_dimension` (E4-8.4).
    pub(crate) fn range_shift(&self) -> Option<RangeShift<'_>> {
        let NormalizedModifier::PriorPeriod { time_dimension, .. } = &self.key.modifier else {
            return None;
        };
        self.shifted_time().map(|time| RangeShift {
            field: time_dimension,
            shift: time.shift,
        })
    }

    /// The name of the base metric.
    pub(crate) fn base(&self) -> &NormalizedName {
        match &self.key.base {
            MetricPath::SemanticModel(name) | MetricPath::Dataset { metric: name, .. } => name,
        }
    }
}

/// The time key of a `prior_period` context query and the shift of its periods (E4-8.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShiftedTime {
    /// The position of the time dimension among the query dimensions, and of the time key
    /// among the dimensions of the context query, which keeps them all.
    pub(crate) position: usize,
    /// The shift of its query-grain periods (CTX-3a.2).
    pub(crate) shift: PeriodShift,
}

/// The time key of a `period_to_date` or `prior_period` context query (E4-8.6).
#[derive(Debug, Clone, PartialEq, Eq)]
enum TimeKey {
    /// `period_to_date`: the branches repeat their rows by this `ToDate`.
    Found(ToDatePlan),
    /// `prior_period`: the result rows match the context rows by the shifted time key.
    Shifted(ShiftedTime),
    /// The query lacks it: `E4-02` at the query metric that reads the context metric.
    Missing,
    /// A window: the branches repeat their rows by this `Window` (WIN-6.2).
    Windowed(WindowPlan),
    /// A window whose time key the query lacks: `E4-04` at the query metric that reads the
    /// window metric (WIN-5.2, WIN-5.4).
    NoWindowKey,
}

/// A context query with the branches E3 resolved for it.
#[derive(Debug, Clone, Copy)]
pub struct ContextBranches<'input> {
    /// The context query.
    pub context: &'input ContextQuery,
    /// Its branches (E3-4).
    pub branches: &'input Branches,
}

/// What two context metrics share a context query by: the same base and the same normalized
/// modifier (E4-8.2).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ContextKey {
    base: MetricPath,
    modifier: NormalizedModifier,
}

/// A modifier, normalized as E4-8.2 compares it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NormalizedModifier {
    /// `share_of_total`: the positions of the query dimensions it keeps, so that two `remove`
    /// values that take out the same query dimensions, `all` and a list of every query
    /// dimension included, compare equal (E4-8.2, CTX-3a.5).
    ShareOfTotal(Vec<usize>),
    /// `period_to_date`: its time dimension and grain.
    PeriodToDate {
        /// The time dimension.
        time_dimension: FieldPath,
        /// The grain of the period.
        grain: Grain,
    },
    /// `prior_period`: its time dimension, grain and offset.
    PriorPeriod {
        /// The time dimension.
        time_dimension: FieldPath,
        /// The unit of the shift.
        grain: Grain,
        /// The number of units shifted back.
        offset: NonZeroU64,
    },
    /// A window: its `time_dimension`, `type`, `periods` and `grain` (WIN-6.1). A window query
    /// is never shared with a context query.
    Window {
        /// The time dimension.
        time_dimension: FieldPath,
        /// The type, with `periods` and `grain` for `trailing`.
        frame: WindowFrame,
    },
}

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
    /// query metric written at `origin`: the one an earlier context metric with the same base
    /// and normalized modifier needs, or a new one after the others (E4-8.2, E4-8.8).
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
    ) -> Result<usize, InvariantViolation> {
        let modifier = match (&metric.context, &metric.window) {
            (Some(context), _) => self.normalized(&context.modifier),
            (None, Some(window)) => NormalizedModifier::Window {
                time_dimension: window.time_dimension.clone(),
                frame: window.frame,
            },
            (None, None) => return Err(InvariantViolation::ContextMetric),
        };
        let key = ContextKey { base, modifier };
        if let Some(position) = self.found.iter().position(|found| found.key == key) {
            return Ok(position);
        }
        let (kept, time, without_range) = self.shape(&key.modifier);
        let query = self.context_query(&key.base, &kept, without_range, origin);
        self.found.push(ContextQuery {
            query,
            metric: metric.name.clone(),
            location: metric.location.clone(),
            kept,
            time,
            reader: origin.clone(),
            key,
        });
        Ok(self.found.len() - 1)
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

    /// The bound query of a context query over `base` that keeps the query dimensions at
    /// `kept`: the query's filters, `paths` and authorization unchanged, no `order_by` and no
    /// `limit`, and its `date_range` unless it is on `without_range` (E4-8.2, E4-8.3,
    /// E4-8.5). Its metric is written where the query metric that reads the context metric
    /// is, at `origin`.
    fn context_query(
        &self,
        base: &MetricPath,
        kept: &[usize],
        without_range: Option<&FieldPath>,
        origin: &QueryLocation,
    ) -> BoundQuery {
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
            authorization: self.query.authorization().to_vec(),
            subgraph: self.query.subgraph().clone(),
        };
        BoundQuery::new(
            Columns::dimensions_then_metrics(dimensions, vec![metric]),
            self.query.time().clone(),
            parts,
        )
    }
}

/// The field a dimension reads, when it is a field dimension.
fn dimension_field(dimension: &BoundDimension) -> Option<&FieldPath> {
    match &dimension.kind {
        BoundDimensionKind::Field { field, .. } => Some(field),
        BoundDimensionKind::Expression { .. } => None,
    }
}

/// The name of `grain`, as the model writes it.
fn grain_name(grain: Grain) -> &'static str {
    match grain {
        Grain::Day => "day",
        Grain::Week => "week",
        Grain::Month => "month",
        Grain::Quarter => "quarter",
        Grain::Year => "year",
    }
}

/// The name of the metric at `path`.
fn metric_name(path: &MetricPath) -> &NormalizedName {
    match path {
        MetricPath::SemanticModel(name) | MetricPath::Dataset { metric: name, .. } => name,
    }
}
