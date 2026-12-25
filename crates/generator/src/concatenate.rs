//! The step of a `Concatenate` (E4-3.18): the rows of its inputs, in order, as one `UNION ALL`
//! of their steps, never `UNION` (SQG-6.4).

use menura_representations::logical_plan::PlanNode;

use crate::body::{SelectBody, text_items, union_all};
use crate::error::{GenerateError, InvariantViolation};
use crate::steps::{StepWriter, error, pass_through};

impl<'input> StepWriter<'input> {
    /// One `SELECT` of the columns of `node` from the step of each of `inputs`, in order,
    /// joined by `UNION ALL`. Every input outputs the columns of `node` under their names, each
    /// cast to its type by the input's own step (E6-4.5).
    pub(crate) fn concatenate(
        &mut self,
        node: &'input PlanNode,
        inputs: &'input [PlanNode],
    ) -> Result<SelectBody, GenerateError> {
        let mut bodies = Vec::with_capacity(inputs.len());
        for input in inputs {
            let written = self.write(input)?;
            bodies.push(SelectBody {
                items: text_items(pass_through(node, input.schema())?),
                from: written.name,
                clauses: Vec::new(),
            });
        }
        let mut bodies = bodies.into_iter();
        let first = bodies
            .next()
            .ok_or_else(|| error(InvariantViolation::NodeOutsideSlice, node))?;
        let others: Vec<SelectBody> = bodies.collect();
        Ok(union_all(self.dialect(), first, &others))
    }
}
