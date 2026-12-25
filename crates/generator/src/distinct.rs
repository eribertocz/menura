//! The step of a `Distinct` (E4-3.20): one row of each set of equal rows of its input, NULLs
//! compared equal (SQN-5.4).

use menura_representations::logical_plan::PlanNode;

use crate::body::{SelectBody, text_items};
use crate::error::GenerateError;
use crate::steps::{StepWriter, pass_through};

impl<'input> StepWriter<'input> {
    /// One `SELECT` of the columns of `node` from the step of `input`, grouped by every one of
    /// them: a `GROUP BY` puts NULLs in one group on DuckDB and on ClickHouse alike, which is
    /// the meaning of `SELECT DISTINCT` (SQN-5.4).
    pub(crate) fn distinct(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
    ) -> Result<SelectBody, GenerateError> {
        let written = self.write(input)?;
        let columns = pass_through(node, input.schema())?;
        let clauses = if node.schema().columns().is_empty() {
            vec!["LIMIT 1".to_owned()]
        } else {
            vec![format!("GROUP BY {}", columns.join(", "))]
        };
        Ok(SelectBody {
            items: text_items(columns),
            from: written.name,
            clauses,
        })
    }
}
