//! The step of a `Filter` node: its input's columns, with the rows its predicate keeps. The
//! predicate of a query filter is traced, so that the plan's filter terms point at the
//! parameters of each comparison (PLN-9.3).

use menura_model::expression::Expression;
use menura_representations::logical_plan::{Operation, PlanNode};

use crate::body::{SelectBody, text_items};
use crate::error::GenerateError;
use crate::expression::Columns;
use crate::steps::{StepWriter, carried_through, pass_through};

impl<'input> StepWriter<'input> {
    /// The rows of `input` that the predicate of `node` keeps, in one `WHERE` clause.
    pub(crate) fn filter(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        predicate: &Expression,
    ) -> Result<SelectBody, GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        // A query `Filter` carries only the columns read after it (E6-4.14); a `RowPolicy`
        // keeps every column of its input.
        let items = if matches!(node.operation(), Operation::Filter { .. }) {
            carried_through(node, input.schema(), &self.carried)?
        } else {
            pass_through(node, input.schema())?
        };
        let over_rank = matches!(input.operation(), Operation::Rank { .. });
        if !over_rank {
            self.parameters.start_trace(node.origin(), predicate);
        }
        let writer = self.writer(node, Columns::Input(input.schema()));
        // The `Filter` over a `Rank` compares rank columns with `keep` integers, which are
        // literals (E6-4.11, RNK-7.2).
        let mut writer = if over_rank {
            writer.writing_literals()
        } else {
            writer
        };
        let condition = writer.write(predicate);
        self.parameters.finish_trace();
        let condition = condition?;
        Ok(SelectBody {
            items: text_items(items),
            from: written.name,
            clauses: vec![format!("WHERE {condition}")],
        })
    }
}
