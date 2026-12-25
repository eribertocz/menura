//! Window metrics (WIN-5, WIN-6): the time key of a window query, checked for `E4-04`, and
//! the `Window` node of each of its branches (WIN-6.2).

use menura_contracts::types::common::{Grain, LogicalType};
use menura_model::expression::Expression;
use menura_model::internal_model::{FieldPath, InternalModel, WindowFrame};
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::{
    NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn, WindowExtent, WindowPeriods,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::Origin;
use menura_representations::paths::{Branch, BranchKind, QueryElement};

use crate::columns::{column_reference, dimension_column};
use crate::dimensions::grain_unit;
use crate::error::{InvariantViolation, PlanError, malformed};
use crate::layout::Layout;
use crate::to_date::{KeyGrain, dimension_grain, field_type};

/// The base of the synthesized column that holds the period t of a `Window` (E6-4.12).
const PERIOD: &str = "menura.period";

/// How the branches of a window query repeat their rows (WIN-6.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowPlan {
    /// The position of the time key among the query's dimensions (WIN-5.1).
    position: usize,
    /// Its field, the `time_dimension` of the window.
    field: FieldPath,
    /// Whether its key truncates the field to the query grain: a `time_grains` grain, or
    /// `DATE_TRUNC` in the SQL form.
    truncated: bool,
    /// The query grain and the periods each window holds.
    periods: WindowPeriods,
}

/// The time key of a window `frame` over `time_dimension` in `query`, or `None` for `E4-04`
/// (WIN-5.1, WIN-5.2, WIN-5.4): exactly one query dimension must have that field, at its
/// `time_grains` grain, or at grain `day` for a `date` without one; a `timestamp` needs a time
/// grain; a `trailing` window needs the query grain to equal its `grain`. A `cumulative` window
/// takes any query grain (WIN-5.3).
pub(crate) fn window_plan(
    query: &BoundQuery,
    model: &InternalModel,
    time_dimension: &FieldPath,
    frame: WindowFrame,
) -> Option<WindowPlan> {
    let mut matching =
        query
            .columns()
            .dimensions()
            .enumerate()
            .filter_map(|(position, dimension)| {
                dimension_grain(&dimension.kind, time_dimension).map(|grain| (position, grain))
            });
    let (Some((position, key_grain)), None) = (matching.next(), matching.next()) else {
        return None;
    };
    let grain = match (key_grain, field_type(model, time_dimension)) {
        (KeyGrain::Truncated(grain), _) => grain,
        (KeyGrain::Plain, Some(LogicalType::Date)) => Grain::Day,
        (KeyGrain::Plain, _) => return None,
    };
    let extent = match frame {
        WindowFrame::Cumulative => WindowExtent::Cumulative,
        WindowFrame::Trailing {
            periods,
            grain: window_grain,
        } if window_grain == grain => WindowExtent::Trailing { periods },
        WindowFrame::Trailing { .. } => return None,
    };
    Some(WindowPlan {
        position,
        field: time_dimension.clone(),
        truncated: matches!(key_grain, KeyGrain::Truncated(_)),
        periods: WindowPeriods { grain, extent },
    })
}

impl WindowPlan {
    /// The step of the branch of `layout` whose keys are `keys`, its periods t read from the
    /// result rows `result` (WIN-6.3).
    ///
    /// # Errors
    ///
    /// An internal error when the time key reads a field outside its instance, or when the
    /// result rows lack the time key.
    pub(crate) fn step(
        &self,
        layout: &Layout<'_>,
        keys: &[NamedExpression],
        result: &PlanNode,
    ) -> Result<WindowStep, InvariantViolation> {
        let element = QueryElement::Dimension(self.position);
        let dimension = layout.element_column(&element, &self.field)?;
        self.step_over(dimension, layout.synthesized(PERIOD), keys, result)
    }

    /// The position of the time key among the query's dimensions (WIN-5.1).
    pub(crate) fn position(&self) -> usize {
        self.position
    }

    /// The step of a branch whose keys are `keys`, its time value read from the column
    /// `dimension`, its period t written to the column `period`, and its periods read from the
    /// result rows `result` (WIN-6.3).
    ///
    /// # Errors
    ///
    /// An internal error when `keys` or the result rows have no time key.
    pub(crate) fn step_over(
        &self,
        dimension: ColumnName,
        period: ColumnName,
        keys: &[NamedExpression],
        result: &PlanNode,
    ) -> Result<WindowStep, InvariantViolation> {
        let key = dimension_column(self.position);
        let key_column = result
            .schema()
            .columns()
            .iter()
            .find(|column| column.name == key)
            .ok_or(InvariantViolation::ForeignField)?;
        let mut keys = keys.to_vec();
        let time_key = keys
            .get_mut(self.position)
            .ok_or(InvariantViolation::ForeignField)?;
        let column = column_reference(period.as_str())?;
        time_key.expression = if self.truncated {
            Expression::DateTrunc {
                unit: grain_unit(self.periods.grain),
                operand: Box::new(column),
            }
        } else {
            column
        };
        Ok(WindowStep {
            dimension,
            period,
            period_type: key_column.logical_type.clone(),
            periods: self.periods,
            result: result.clone(),
            key,
            keys,
        })
    }
}

/// The `Window` of one branch: the node over the rows of the branch, and the keys of its
/// `Deduplicate` and `Aggregate`, whose time key reads the period t (WIN-6.2, E4-4.0f).
pub(crate) struct WindowStep {
    /// The column of the time value.
    dimension: ColumnName,
    /// The column of t.
    period: ColumnName,
    /// The type of t: that of the time key of the result rows.
    period_type: LogicalType,
    /// The query grain and the periods each window holds.
    periods: WindowPeriods,
    /// The result rows the periods t are read from (WIN-6.3).
    result: PlanNode,
    /// The column of `result` that holds the time key.
    key: ColumnName,
    /// The branch keys, the time key reading t.
    pub(crate) keys: Vec<NamedExpression>,
}

impl WindowStep {
    /// The column of the time value the step reads.
    pub(crate) fn dimension(&self) -> &ColumnName {
        &self.dimension
    }

    /// The `Window` of `input`, whose origin is `origin`: its output is the columns of
    /// `input`, then t, never NULL (WIN-6.2).
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::ForeignField`] when `input` lacks the time value.
    pub(crate) fn node(
        &self,
        input: PlanNode,
        origin: Origin,
    ) -> Result<PlanNode, InvariantViolation> {
        if !input
            .schema()
            .columns()
            .iter()
            .any(|column| column.name == self.dimension)
        {
            return Err(InvariantViolation::ForeignField);
        }
        let mut columns = input.schema().columns().to_vec();
        columns.push(SchemaColumn {
            name: self.period.clone(),
            logical_type: self.period_type.clone(),
            nullable: false,
        });
        PlanNode::new(
            Operation::Window {
                input: Box::new(input),
                dimension: self.dimension.clone(),
                periods: self.periods,
                keys: Box::new(self.result.clone()),
                key: self.key.clone(),
                period: self.period.clone(),
            },
            OutputSchema::new(columns),
            origin,
        )
        .map_err(malformed)
    }
}

/// The `Window` of the branches of a window query, and the result rows it reads its periods
/// from (WIN-6.3).
#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowKeys<'input> {
    /// The `Window` of the branches.
    pub(crate) plan: &'input WindowPlan,
    /// The result rows, before any `Lookup`.
    pub(crate) result: &'input PlanNode,
}

/// The `Window` of `branch`, whose layout is `layout` and keys `keys`, in a window query
/// (WIN-6.2). A semi-additive branch has none, since E0 rejects a semi-additive base
/// (`E0C-78`).
pub(crate) fn window_step(
    window: Option<WindowKeys<'_>>,
    branch: &Branch,
    layout: &Layout<'_>,
    keys: &[NamedExpression],
    origin: &Origin,
) -> Result<Option<WindowStep>, PlanError> {
    let Some(WindowKeys { plan, result }) = window else {
        return Ok(None);
    };
    let step = match branch.kind {
        BranchKind::SemiAdditive { .. } | BranchKind::Relation { .. } | BranchKind::Keys => {
            Err(InvariantViolation::ContextMetric)
        }
        BranchKind::Plain => plan.step(layout, keys, result),
    };
    step.map(Some)
        .map_err(|violation| PlanError::invariant(violation, origin))
}
