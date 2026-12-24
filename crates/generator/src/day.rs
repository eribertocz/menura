//! The day a time value belongs to (POP-3.5, E6-5.2, E6-7.6), and the first instant of a day,
//! each as the dialect writes it in the query time zone.

use menura_contracts::types::common::LogicalType;
use menura_representations::logical_plan::PlanNode;

use crate::error::{GenerateError, InvariantViolation};
use crate::expression::Columns;
use crate::steps::{StepWriter, error};

impl<'input> StepWriter<'input> {
    /// The day of `value`, a time value of `logical_type` read by `node` from `input`, as a
    /// date. The time-zone parameter is bound only when the value needs it (E6-4.2).
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::UnsupportedType`] for a type without a day in the dialect.
    pub(crate) fn day_sql(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        value: &str,
        logical_type: &LogicalType,
    ) -> Result<String, GenerateError> {
        let dialect = self.dialect();
        let mut writer = self.writer(node, Columns::Input(input.schema()));
        dialect
            .day_of(&mut writer, value, logical_type)
            .ok_or_else(|| error(InvariantViolation::UnsupportedType, node))
    }

    /// `start`, a date, as a value of `logical_type` in `node`: the date, or the midnight that
    /// starts it, in the query time zone for `timestamp with time zone` (E6-4.10).
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::UnsupportedType`] for a type the dialect cannot write it as.
    pub(crate) fn start_sql(
        &mut self,
        node: &'input PlanNode,
        start: &str,
        logical_type: &LogicalType,
    ) -> Result<String, GenerateError> {
        let dialect = self.dialect();
        let mut writer = self.writer(node, Columns::Input(node.schema()));
        dialect
            .start_of_day(&mut writer, start, logical_type)
            .ok_or_else(|| error(InvariantViolation::UnsupportedType, node))
    }
}
