//! The names of the output columns under the JSON result binding (QRY-8.3): each entry's
//! reference in the spelling of the model, and its alias as written when it has one.

use menura_contracts::types::common::ResultBinding;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::{
    BoundDimension, BoundDimensionKind, BoundMetric, BoundMetricKind, BoundQuery, MetricPath,
};
use menura_representations::columns::{Columns, OutputColumn};
use menura_representations::query_tree::QueryTree;
use menura_representations::result_names::ResultName;

use crate::error::{BindError, InvariantViolation};

/// `query` under the result binding of `tree`: unchanged under the SQL result binding, and with
/// the name and `expression` of each column under the JSON result binding (QRY-8.3).
///
/// # Errors
///
/// [`BindError::Invariant`] when a column of a tree under the JSON result binding is not a
/// reference to a field or a metric: only the wide-table form has that binding (QRY-8.5).
pub(crate) fn with_result_binding(
    tree: &QueryTree,
    model: &InternalModel,
    query: BoundQuery,
) -> Result<BoundQuery, BindError> {
    match tree.result_binding() {
        ResultBinding::Sql => Ok(query),
        ResultBinding::Json => {
            let names = json_names(tree, model, query.columns())?;
            Ok(query.with_json_names(names))
        }
    }
}

/// The name of each column of `columns`, in output order: its alias as written, when `tree`
/// records one, and otherwise its `expression`; the grouping output keeps its name, without
/// `expression` (SQG-9.3).
fn json_names(
    tree: &QueryTree,
    model: &InternalModel,
    columns: &Columns<BoundDimension, BoundMetric>,
) -> Result<Vec<ResultName>, BindError> {
    columns
        .iter()
        .enumerate()
        .map(|(position, column)| {
            if let OutputColumn::Metric(BoundMetric {
                kind: BoundMetricKind::Grouping(_),
                output_name,
                ..
            }) = column
            {
                // The grouping output of `grouping_sets` reads no entry of the model: it keeps
                // its name as written and has no `expression`, as a rank column (SQG-9.3).
                return Ok(ResultName {
                    name: output_name.as_str().to_owned(),
                    expression: None,
                });
            }
            let expression = expression(model, column)?;
            let name = tree
                .alias(position)
                .map_or_else(|| expression.clone(), |alias| alias.as_str().to_owned());
            Ok(ResultName {
                name,
                expression: Some(expression),
            })
        })
        .collect()
}

/// The reference of `column` in the spelling of the model (QRY-8.3).
fn expression(
    model: &InternalModel,
    column: &OutputColumn<BoundDimension, BoundMetric>,
) -> Result<String, BindError> {
    let names = model.declared_names();
    match column {
        OutputColumn::Dimension(dimension) => match &dimension.kind {
            BoundDimensionKind::Field { field, .. } => Ok(names.field_reference(field)),
            BoundDimensionKind::Expression { .. } => Err(BindError::invariant(
                InvariantViolation::SqlFormElement,
                &dimension.origin,
            )),
        },
        OutputColumn::Metric(metric) => match &metric.kind {
            BoundMetricKind::Reference(MetricPath::SemanticModel(name)) => {
                Ok(names.metric_reference(name))
            }
            BoundMetricKind::Reference(MetricPath::Dataset { dataset, metric }) => {
                Ok(names.dataset_metric_reference(dataset, metric))
            }
            BoundMetricKind::Inline(_) | BoundMetricKind::Grouping(_) => Err(BindError::invariant(
                InvariantViolation::SqlFormElement,
                &metric.origin,
            )),
        },
    }
}
