//! The steps of ordered rows: a `Sort`, whose `ORDER BY` the steps above it restate, and a
//! `Limit` (E6-4.8, E6-4.11).

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_representations::logical_plan::{OutputSchema, PlanNode, SortItem};

use crate::body::SelectBody;
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::steps::{Step, StepWriter, error, pass_through};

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
            .map(|item| sort_term(node, input.schema(), item))
            .collect::<Result<Vec<_>, _>>()?;
        let ordering = format!("ORDER BY {}", terms.join(", "));
        let body = SelectBody {
            items: pass_through(node, input.schema())?,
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
            items: pass_through(node, input.schema())?,
            from: written.name,
            clauses,
        };
        Ok((body, written.ordering, "limit"))
    }
}

/// `"column" ASC NULLS FIRST`: the NULL order is always written (E6-4.8).
fn sort_term(
    node: &PlanNode,
    input: &OutputSchema,
    item: &SortItem,
) -> Result<String, GenerateError> {
    if !input
        .columns()
        .iter()
        .any(|column| column.name == item.column)
    {
        return Err(error(InvariantViolation::UnknownColumn, node));
    }
    let direction = match item.direction {
        Direction::Asc => "ASC",
        Direction::Desc => "DESC",
    };
    let nulls = match item.nulls {
        NullsOrder::First => "NULLS FIRST",
        NullsOrder::Last => "NULLS LAST",
    };
    Ok(format!(
        "{} {direction} {nulls}",
        quote(item.column.as_str())
    ))
}
