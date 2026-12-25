//! The step of a `SetOperation` (E4-3.19): the rows of its two inputs combined by `UNION`,
//! `INTERSECT` or `EXCEPT`, `ALL` or `DISTINCT`, written in full so that no session setting
//! decides the form (SQN-5.1, E6-4.10).

use menura_representations::logical_plan::{PlanNode, SetOperator};

use crate::body::{SelectBody, combined, text_items};
use crate::error::GenerateError;
use crate::steps::{StepWriter, pass_through};

impl<'input> StepWriter<'input> {
    /// One `SELECT` of the columns of `node` from the step of `left`, then the operator
    /// `kind` with its form, then the same `SELECT` from the step of `right`. Each input
    /// outputs the columns of `node` under their names, cast by its own step (SQN-5.5).
    pub(crate) fn set_operation(
        &mut self,
        node: &'input PlanNode,
        kind: SetOperator,
        all: bool,
        left: &'input PlanNode,
        right: &'input PlanNode,
    ) -> Result<SelectBody, GenerateError> {
        let mut bodies = Vec::with_capacity(2);
        for input in [left, right] {
            let written = self.write(input)?;
            bodies.push(SelectBody {
                items: text_items(pass_through(node, input.schema())?),
                from: written.name,
                clauses: Vec::new(),
            });
        }
        let form = if all { "ALL" } else { "DISTINCT" };
        let operator = format!("{} {form}", kind.keyword());
        let mut bodies = bodies.into_iter();
        let (Some(first), Some(second)) = (bodies.next(), bodies.next()) else {
            return Err(crate::steps::error(
                crate::error::InvariantViolation::NodeOutsideSlice,
                node,
            ));
        };
        Ok(combined(self.dialect(), first, operator, &second))
    }
}
