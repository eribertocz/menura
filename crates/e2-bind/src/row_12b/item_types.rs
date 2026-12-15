//! The first check of row 12b (E1-4.2): each SQL `SELECT` item that is a scalar expression over
//! `AGG(…)` terms is typed as a derived metric expression is, with each `AGG(metric)` of the
//! metric's result type. The first item in `SELECT` order with a typing problem (`E0F-03` to
//! `E0F-08`) is reported at that item, with the E0.f code.

use menura_expressions::typing::{
    Aggregates, MetricAggregates, Outcome, Stop, Typed, TypingScope, type_expression,
};
use menura_model::expression::Reference;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::{BoundDimension, BoundMetric, BoundMetricKind};
use menura_representations::columns::{Columns, OutputColumn};

use super::filter_types::typed;
use crate::error::{BindCode, BindDiagnostic};
use crate::names::identifier_name;

/// The first inline metric of `columns`, in `SELECT` order, whose expression has a typing
/// problem.
pub(crate) fn check_item_types(
    model: &InternalModel,
    columns: &Columns<BoundDimension, BoundMetric>,
) -> Result<(), BindDiagnostic> {
    let fields = |_: &Reference| -> Outcome<Typed> { Err(Stop::ReportedElsewhere) };
    let metrics = |reference: &Reference| metric_type(model, reference);
    let scope = TypingScope::new(&fields, Aggregates::Allowed)
        .with_metric_aggregates(MetricAggregates::Typed(&metrics));
    for column in columns.iter() {
        let OutputColumn::Metric(metric) = column else {
            continue;
        };
        let BoundMetricKind::Inline(expression) = &metric.kind else {
            continue;
        };
        if let Err(Stop::Problem { code, message, .. }) = type_expression(expression, &scope) {
            return Err(BindDiagnostic::new(
                BindCode::ItemType(code),
                format!("this SELECT item is not valid: {message}"),
                &metric.origin,
            ));
        }
    }
    Ok(())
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
