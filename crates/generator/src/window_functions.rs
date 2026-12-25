//! The step of a `WindowFunctions` node (E4-3.21, SQN-6.6): the columns of its input, then each
//! window function over every input row, cast to its column type (SQN-6.5). Each `ORDER BY`
//! term writes its NULL placement (SQN-6.4); the dialect writes the call and may set the frame
//! its call needs.

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_model::expression::{Expression, IntegerLiteral, Literal};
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
            let (mut arguments, count) = self.call_values(node, input, function)?;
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
            let call = dialect.window_call(function.function, &arguments, count.as_deref());
            let frame = function
                .frame
                .map(|frame| self.frame_clause(node, input, frame))
                .transpose()?;
            let dialect = self.dialect();
            let over = over_clause(dialect, function, frame, input.schema())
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

    /// The written arguments of `function` and its written count (the `n` of `NTILE` and
    /// `NTH_VALUE`, the offset of `LAG` and `LEAD`), in text order: the first argument, then
    /// the count, then the other arguments, so that bound parameters are numbered as the SQL
    /// text shows them (E6-4.2). The count is a value of the query, a bound parameter
    /// (SQN-7.2).
    fn call_values(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        function: &'input WindowFunctionColumn,
    ) -> Result<(Vec<String>, Option<String>), GenerateError> {
        let mut arguments = Vec::with_capacity(function.arguments.len());
        let mut count = None;
        for (index, argument) in function.arguments.iter().enumerate() {
            if index == 1 {
                count = self.bound_count(node, input, function.function)?;
            }
            arguments.push(self.expression(node, Columns::Input(input.schema()), argument)?);
        }
        if function.arguments.len() < 2 {
            count = self.bound_count(node, input, function.function)?;
        }
        Ok((arguments, count))
    }

    /// The count of `function` written as a bound parameter, when it has one.
    fn bound_count(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        function: WindowFunction,
    ) -> Result<Option<String>, GenerateError> {
        match function {
            WindowFunction::Ntile(count)
            | WindowFunction::Lag(count)
            | WindowFunction::Lead(count)
            | WindowFunction::NthValue(count) => self.bound_integer(node, input, count).map(Some),
            _ => Ok(None),
        }
    }

    /// The frame clause of `frame` (SQN-6.3), each of its row counts a bound parameter
    /// (SQN-7.2).
    fn frame_clause(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        frame: WindowFrame,
    ) -> Result<String, GenerateError> {
        Ok(match frame {
            WindowFrame::RowsToCurrent => {
                "ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW".to_owned()
            }
            WindowFrame::RowsPrecedingToCurrent(preceding) => {
                let preceding = self.bound_integer(node, input, preceding)?;
                format!("ROWS BETWEEN {preceding} PRECEDING AND CURRENT ROW")
            }
            WindowFrame::RowsPrecedingToFollowing(preceding, following) => {
                let preceding = self.bound_integer(node, input, preceding)?;
                let following = self.bound_integer(node, input, following)?;
                format!("ROWS BETWEEN {preceding} PRECEDING AND {following} FOLLOWING")
            }
            WindowFrame::RangeToCurrent => {
                "RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW".to_owned()
            }
        })
    }

    /// The integer `value` of the query, written as a bound parameter (E6-4.2).
    fn bound_integer(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        value: u32,
    ) -> Result<String, GenerateError> {
        let literal = IntegerLiteral::new(&value.to_string())
            .ok_or_else(|| error(InvariantViolation::MalformedFunctionCall, node))?;
        let expression = Expression::Literal(Literal::Integer(literal));
        self.expression(node, Columns::Input(input.schema()), &expression)
    }
}

/// The window clause of `function` over the columns of `input`: its `PARTITION BY`, its
/// `ORDER BY` with an explicit direction and NULL placement for each term, and its written
/// `frame`, each when it has one; `None` when it names a column `input` does not have.
fn over_clause(
    dialect: &dyn Dialect,
    function: &WindowFunctionColumn,
    frame: Option<String>,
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
    if let Some(frame) = dialect.window_frame(function.function, frame) {
        parts.push(frame);
    }
    Some(parts.join(" "))
}
