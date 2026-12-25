//! The first check of row 12b (E1-4.2): each SQL `SELECT` item that is a scalar expression over
//! `AGG(…)` terms is typed as a derived metric expression is, with each `AGG(metric)` of the
//! metric's result type. The first item in `SELECT` order with a typing problem (`E0F-03` to
//! `E0F-09`) is reported at that item, with the E0.f code; a problem located at a located
//! literal is reported where that literal is written (E0F-3.1, E0F-12.4).
//!
//! Each item that is a scalar expression over fields, a value column of the SQL form, is typed
//! in the same order with the types of its fields (SQN-3.6).

use menura_expressions::typing::{
    Aggregates, MetricAggregates, Outcome, Stop, Typed, TypingScope, type_expression,
};
use menura_model::expression::Reference;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::{
    BoundDimension, BoundDimensionKind, BoundMetric, BoundMetricKind,
};
use menura_representations::columns::{Columns, OutputColumn};
use menura_representations::grouping::GroupingSet;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{QueryDimension, QueryMetric};

use super::filter_types::{field_type, typed};
use crate::error::{BindCode, BindDiagnostic};
use crate::names::identifier_name;

/// The first inline metric of `columns`, in `SELECT` order, whose expression has a typing
/// problem.
///
/// `written` holds the columns of the query tree: the item written where a metric's origin is
/// gives where each of its located literals is written.
pub(crate) fn check_item_types(
    model: &InternalModel,
    columns: &Columns<BoundDimension, BoundMetric>,
    written: &Columns<QueryDimension, QueryMetric>,
) -> Result<(), BindDiagnostic> {
    let fields = |_: &Reference| -> Outcome<Typed> { Err(Stop::ReportedElsewhere) };
    let metrics = |reference: &Reference| metric_type(model, reference);
    let scope = TypingScope::new(&fields, Aggregates::Allowed)
        .with_metric_aggregates(MetricAggregates::Typed(&metrics));
    for column in columns.iter() {
        let metric = match column {
            OutputColumn::Metric(metric) => metric,
            OutputColumn::Dimension(dimension) => {
                check_dimension_type(model, dimension)?;
                continue;
            }
        };
        let typed_expression = match &metric.kind {
            BoundMetricKind::Inline(expression) => expression.clone(),
            // Each `GROUPING (…)` term is of type `integer` (SQG-3.2): typed as the integer it
            // holds in a row of the empty set.
            BoundMetricKind::Grouping(item) => {
                item.value(&GroupingSet::new(Vec::new(), String::new()))
            }
            BoundMetricKind::Reference(_) => continue,
        };
        let expression = &typed_expression;
        if let Err(Stop::Problem {
            code,
            message,
            literal,
        }) = type_expression(expression, &scope)
        {
            let literal_origin =
                literal.and_then(|literal| written_literal(written, &metric.origin, literal));
            return Err(BindDiagnostic::new(
                BindCode::ItemType(code),
                format!("this SELECT item is not valid: {message}"),
                literal_origin.unwrap_or(&metric.origin),
            ));
        }
    }
    Ok(())
}

/// The typing problem of `dimension` when it is a scalar expression over the fields of a
/// dataset: each unqualified reference names a field of that dataset.
fn check_dimension_type(
    model: &InternalModel,
    dimension: &BoundDimension,
) -> Result<(), BindDiagnostic> {
    let BoundDimensionKind::Expression {
        dataset,
        expression,
    } = &dimension.kind
    else {
        return Ok(());
    };
    let fields = |reference: &Reference| {
        if reference.qualifier.is_some() {
            return field_type(model, reference);
        }
        model
            .dataset(dataset)
            .and_then(|dataset| dataset.field(&identifier_name(&reference.name)))
            .and_then(|field| field.typed.as_ref())
            .map(typed)
            .ok_or(Stop::ReportedElsewhere)
    };
    let scope = TypingScope::new(&fields, Aggregates::NotAllowed);
    match type_expression(expression, &scope) {
        Err(Stop::Problem { code, message, .. }) => Err(BindDiagnostic::new(
            BindCode::ItemType(code),
            format!("this SELECT item is not valid: {message}"),
            &dimension.origin,
        )),
        Ok(_) | Err(Stop::ReportedElsewhere) => Ok(()),
    }
}

/// Where the located literal at position `literal`, in written order, of the item written at
/// `origin` is written, when the tree knows it.
fn written_literal<'tree>(
    written: &'tree Columns<QueryDimension, QueryMetric>,
    origin: &QueryLocation,
    literal: usize,
) -> Option<&'tree QueryLocation> {
    written
        .metrics()
        .find(|metric| &metric.origin == origin)
        .and_then(|metric| metric.literal_origins.get(literal))
}

/// The type E0.f gave the metric that `AGG(reference)` names: a metric of the semantic model,
/// or a dataset metric when the reference is qualified (E2-2). Rows 3 to 12a resolved every
/// such reference to a usable metric, so any other reference is left to those checks.
fn metric_type(model: &InternalModel, reference: &Reference) -> Outcome<Typed> {
    let name = identifier_name(&reference.name);
    let metric = match &reference.qualifier {
        None => model.metric(&name),
        Some(dataset) => model
            .dataset(&identifier_name(dataset))
            .and_then(|dataset| dataset.metrics.iter().find(|metric| metric.name == name)),
    };
    metric
        .and_then(|metric| metric.typed.as_ref())
        .map(typed)
        .ok_or(Stop::ReportedElsewhere)
}
