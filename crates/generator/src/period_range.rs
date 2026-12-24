//! The step of a `PeriodRange` node (CHK-7.4): the rows whose coverage day lies in the range of
//! the bound periods, each bound read in its canonical form (CAT-5.1) from its shape.

use menura_contracts::types::descriptions::Binding;
use menura_representations::logical_plan::PlanNode;
use menura_representations::names::ColumnName;

use crate::body::{SelectBody, text_items};
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::steps::{StepWriter, error, pass_through};

impl<'input> StepWriter<'input> {
    /// The step of `input`, then the step that keeps its rows whose day of `coverage`
    /// (POP-3.5) is on or after the first day of `period_from` and on or before the last day
    /// of `period_to`. A NULL day compares to unknown, so its row is not kept.
    pub(crate) fn period_range(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        coverage: &ColumnName,
    ) -> Result<SelectBody, GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let column = input
            .schema()
            .columns()
            .iter()
            .find(|column| &column.name == coverage)
            .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
        let day = self.day_sql(node, input, &quote(coverage.as_str()), &column.logical_type)?;
        // The day is written first, so its time-zone slot is bound first (E6-4.2).
        let dialect = self.dialect();
        let text = dialect.text_type();
        let from = dialect.placeholder(self.parameters.bind_slot(Binding::PeriodFrom), &text);
        let to = dialect.placeholder(self.parameters.bind_slot(Binding::PeriodTo), &text);
        Ok(SelectBody {
            items: text_items(pass_through(node, input.schema())?),
            from: written.name,
            clauses: vec![format!(
                "WHERE {day} >= {} AND {day} <= {}",
                dialect.first_day_of_period(&from),
                dialect.last_day_of_period(&to)
            )],
        })
    }
}
