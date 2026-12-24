//! The steps of ordered rows: a `Sort`, whose `ORDER BY` the steps above it restate, and a
//! `Limit` (E6-4.8, E6-4.11).

use menura_representations::logical_plan::{PlanNode, SortItem};

use crate::body::{SelectBody, text_items};
use crate::error::GenerateError;
use crate::steps::{Step, StepWriter, pass_through};
use crate::typed_columns::sort_term;

impl<'input> StepWriter<'input> {
    /// The `ORDER BY` of the `Sort` `node` (E6-4.8), which the steps above it restate.
    pub(crate) fn sort(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        items: &[SortItem],
    ) -> Result<Step, GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let terms = items
            .iter()
            .map(|item| sort_term(self.dialect(), node, input.schema(), item))
            .collect::<Result<Vec<_>, _>>()?;
        let ordering = format!("ORDER BY {}", terms.join(", "));
        let body = SelectBody {
            items: text_items(pass_through(node, input.schema())?),
            from: written.name,
            clauses: vec![ordering.clone()],
        };
        Ok((body, Some(ordering), "sort"))
    }

    /// `LIMIT n`, after the order of the `Sort` below it, restated (E6-4.11: `n` is a literal).
    pub(crate) fn limit(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        rows: u64,
    ) -> Result<Step, GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let mut clauses: Vec<String> = written.ordering.iter().cloned().collect();
        clauses.push(format!("LIMIT {rows}"));
        let body = SelectBody {
            items: text_items(pass_through(node, input.schema())?),
            from: written.name,
            clauses,
        };
        Ok((body, written.ordering, "limit"))
    }
}
