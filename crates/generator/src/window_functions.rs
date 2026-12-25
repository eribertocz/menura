//! The step of a `WindowFunctions` node (E4-3.21, SQN-6.6): the columns of its input, then each
//! window function over every input row, cast to its column type (SQN-6.5). Each `ORDER BY`
//! term writes its NULL placement (SQN-6.4); the dialect writes the call and may set the frame
//! its call needs.

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_representations::logical_plan::{
    OutputSchema, PlanNode, WindowFrame, WindowFunction, WindowFunctionColumn,
};

use crate::body::{SelectBody, text_items};
use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::expression::Columns;
use crate::identifiers::quote;
use crate::steps::{StepWriter, error};
use crate::typed_columns::cast_column;

impl<'input> StepWriter<'input> {
    /// The body of the `WindowFunctions` `node` over `input` with `functions`.
    pub(crate) fn window_functions(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        functions: &'input [WindowFunctionColumn],
    ) -> Result<SelectBody, GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let mut items: Vec<String> = input
            .schema()
            .columns()
            .iter()
            .map(|column| quote(column.name.as_str()))
            .collect();
        for function in functions {
            let mut arguments = function
                .arguments
                .iter()
                .map(|argument| self.expression(node, Columns::Input(input.schema()), argument))
                .collect::<Result<Vec<_>, _>>()?;
            let dialect = self.dialect();
            if matches!(
                function.function,
                WindowFunction::Lag(_) | WindowFunction::Lead(_)
            ) {
                // The value and its default have the type of the column under the CASE rule
                // (SQN-6.1, SQN-6.5).
                for argument in &mut arguments {
                    *argument = cast_column(dialect, node, function.name.as_str(), argument)?;
                }
            }
            let call = dialect.window_call(function.function, &arguments);
            let over = over_clause(dialect, function, input.schema())
                .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
            let value = format!("{call} OVER ({over})");
            let value = cast_column(dialect, node, function.name.as_str(), &value)?;
            items.push(format!("{value} AS {}", quote(function.name.as_str())));
        }
        Ok(SelectBody {
            items: text_items(items),
            from: written.name,
            clauses: Vec::new(),
        })
    }
}

/// The window clause of `function` over the columns of `input`: its `PARTITION BY`, its
/// `ORDER BY` with an explicit direction and NULL placement for each term, and its frame, each
/// when it has one; `None` when it names a column `input` does not have.
fn over_clause(
    dialect: &dyn Dialect,
    function: &WindowFunctionColumn,
    input: &OutputSchema,
) -> Option<String> {
    let mut parts = Vec::new();
    if !function.partition.is_empty() {
        let partition = function
            .partition
            .iter()
            .map(|name| {
                let column = input.columns().iter().find(|column| column.name == *name)?;
                Some(dialect.partition_terms(&quote(name.as_str()), &column.logical_type))
            })
            .collect::<Option<Vec<_>>>()?;
        parts.push(format!("PARTITION BY {}", partition.join(", ")));
    }
    if !function.order.is_empty() {
        let order = function
            .order
            .iter()
            .map(|item| {
                let column = input
                    .columns()
                    .iter()
                    .find(|column| column.name == item.column)?;
                let direction = match item.direction {
                    Direction::Asc => "ASC",
                    Direction::Desc => "DESC",
                };
                let nulls = match item.nulls {
                    NullsOrder::First => "NULLS FIRST",
                    NullsOrder::Last => "NULLS LAST",
                };
                Some(dialect.window_sort_terms(
                    &quote(item.column.as_str()),
                    &column.logical_type,
                    direction,
                    nulls,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        parts.push(format!("ORDER BY {}", order.join(", ")));
    }
    let frame = function.frame.map(frame_clause);
    if let Some(frame) = dialect.window_frame(function.function, frame) {
        parts.push(frame);
    }
    Some(parts.join(" "))
}

/// The frame clause of `frame` (SQN-6.3).
fn frame_clause(frame: WindowFrame) -> String {
    match frame {
        WindowFrame::RowsToCurrent => "ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW".to_owned(),
        WindowFrame::RowsPrecedingToCurrent(preceding) => {
            format!("ROWS BETWEEN {preceding} PRECEDING AND CURRENT ROW")
        }
        WindowFrame::RowsPrecedingToFollowing(preceding, following) => {
            format!("ROWS BETWEEN {preceding} PRECEDING AND {following} FOLLOWING")
        }
        WindowFrame::RangeToCurrent => {
            "RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW".to_owned()
        }
    }
}
