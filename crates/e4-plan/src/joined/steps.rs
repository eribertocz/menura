//! The `ToDate` of a `period_to_date` context query and the `Window` of a window query of a
//! query with a join (SQJ-5.9): it follows the `Filter` of `WHERE` and precedes the
//! `Deduplicate` of the measured instance, whose group then reads the period t, so a source row
//! counts once for each t whatever the number of joined rows it has.

use menura_model::expression::Expression;
use menura_representations::bound_query::BoundJoins;
use menura_representations::logical_plan::{NamedExpression, PlanNode};
use menura_representations::names::ColumnName;
use menura_representations::origin::Origin;

use super::names::RelationColumns;
use crate::error::{InvariantViolation, PlanError};
use crate::query_rows::ContextShape;
use crate::to_date::ToDateStep;
use crate::window::WindowStep;

/// The base of the synthesized column that holds the period t (E6-4.12).
const PERIOD: &str = "menura.period";

/// The step a branch of a measured instance takes before its `Deduplicate`.
pub(super) enum RowsStep {
    /// The `ToDate` of a `period_to_date` context query (E4-8.5).
    ToDate(ToDateStep),
    /// The `Window` of a window query (WIN-6.2).
    Window(Box<WindowStep>),
}

impl RowsStep {
    /// The keys of the `Deduplicate` and the `Aggregate` after the step: the time key reads t.
    pub(super) fn keys(&self) -> &[NamedExpression] {
        match self {
            Self::ToDate(step) => &step.keys,
            Self::Window(step) => &step.keys,
        }
    }

    /// The step over `rows`, whose origin is `origin`.
    ///
    /// # Errors
    ///
    /// An internal error when `rows` lack the time value.
    pub(super) fn node(&self, rows: PlanNode, origin: &Origin) -> Result<PlanNode, PlanError> {
        let failed = |violation| PlanError::invariant(violation, origin);
        match self {
            Self::ToDate(step) => step.node(rows, origin.clone()).map_err(failed),
            Self::Window(step) => step.node(rows, origin.clone()).map_err(failed),
        }
    }
}

/// The step of the context query of `shape`, whose relations and joins are `joins` and whose
/// branch keys are `keys`; `None` for a query or a context query without one.
///
/// # Errors
///
/// An internal error when the time key reads no field, which E4-8.6 and WIN-5.1 never let
/// through.
pub(super) fn rows_step(
    shape: &ContextShape<'_>,
    joins: &BoundJoins,
    columns: &RelationColumns,
    keys: &[NamedExpression],
) -> Result<Option<RowsStep>, InvariantViolation> {
    let period = columns.synthesized(PERIOD);
    if let Some(plan) = shape.to_date {
        let dimension = time_column(joins, columns, plan.position())?;
        return plan
            .step_over(dimension, period, keys)
            .map(|step| Some(RowsStep::ToDate(step)));
    }
    if let Some(window) = shape.window {
        let dimension = time_column(joins, columns, window.plan.position())?;
        return window
            .plan
            .step_over(dimension, period, keys, window.result)
            .map(|step| Some(RowsStep::Window(Box::new(step))));
    }
    Ok(None)
}

/// The plan column of the field the dimension at `position` reads: the time key, a field or
/// `DATE_TRUNC` of a field (E4-8.6, WIN-5.1, SQJ-5.9).
fn time_column(
    joins: &BoundJoins,
    columns: &RelationColumns,
    position: usize,
) -> Result<ColumnName, InvariantViolation> {
    let dimension = joins
        .dimensions
        .get(position)
        .ok_or(InvariantViolation::ForeignField)?;
    let field = match &dimension.expression {
        Expression::DateTrunc { operand, .. } => operand.as_ref(),
        expression => expression,
    };
    match columns.over_columns(field, joins)? {
        Expression::Reference(reference) => Ok(ColumnName::new(reference.name.text())),
        _ => Err(InvariantViolation::ForeignField),
    }
}
