//! The step of a `Deduplicate` node (E4-3.5, E6-4.14): one row per (`group`, `identity`) pair.

use menura_model::expression::Expression;
use menura_representations::logical_plan::PlanNode;
use menura_representations::names::ColumnName;

use crate::body::{SelectBody, text_items};
use crate::error::{GenerateError, InvariantViolation};
use crate::expression::Columns;
use crate::identifiers::quote;
use crate::steps::{StepWriter, carried_through, error};
use crate::window::holds_relation_join;

impl<'input> StepWriter<'input> {
    /// The columns of `input`, keeping one row of each partition by the `group` expressions,
    /// already truncated to their grains, then the `identity` columns. `PARTITION BY` compares
    /// NULLs as equal, as `group` requires (E4-4.0f).
    ///
    /// The rows of one partition share their home row and their group values, so the home
    /// columns and the group are the same whichever row is kept. The other joined columns may
    /// differ between those rows: the node's schema is its input's (E4-3.5), and the step
    /// carries only the columns read after it (E6-4.14), which the `Aggregate` above reads:
    /// the group and the home columns.
    pub(crate) fn deduplicate(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        group: &[Expression],
        identity: &[ColumnName],
    ) -> Result<SelectBody, GenerateError> {
        if identity.is_empty() {
            return Err(error(InvariantViolation::EmptyIdentity, node));
        }
        let written = self.write_shared(input)?;
        self.parameters.start_node(node.origin());
        let mut partition = Vec::new();
        for expression in group {
            partition.push(self.expression(node, Columns::Input(input.schema()), expression)?);
        }
        let joined = holds_relation_join(input);
        let mut padded = Vec::new();
        for name in identity {
            let column = input_column(node, input, name)?;
            if joined && is_nullable(input, name) {
                padded.push(format!("{column} IS NOT NULL"));
            }
            partition.push(column);
        }
        let mut clauses = Vec::new();
        if !padded.is_empty() {
            clauses.push(format!("WHERE {}", padded.join(" AND ")));
        }
        clauses.push(format!(
            "QUALIFY ROW_NUMBER() OVER (PARTITION BY {}) = 1",
            partition.join(", ")
        ));
        Ok(SelectBody {
            items: text_items(carried_through(node, input.schema(), &self.carried)?),
            from: written.name,
            clauses,
        })
    }
}

/// Whether the identity column `name` of `input` can be NULL: in a SQL-form query with a join,
/// the identity of an instance an outer join pads, whose padded rows derive from no source row
/// and are removed (E4-3.5, SQJ-5.2).
fn is_nullable(input: &PlanNode, name: &ColumnName) -> bool {
    input
        .schema()
        .columns()
        .iter()
        .any(|column| &column.name == name && column.nullable)
}

/// The quoted column `name` of `input`.
fn input_column(
    node: &PlanNode,
    input: &PlanNode,
    name: &ColumnName,
) -> Result<String, GenerateError> {
    input
        .schema()
        .columns()
        .iter()
        .any(|column| &column.name == name)
        .then(|| quote(name.as_str()))
        .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))
}
