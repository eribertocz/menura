//! The `WindowFunctions` node of a block (E4-3.21, SQN-6.6): each window function over the
//! columns of the block without them, each adding one column typed as SQN-6.5 states.

use menura_contracts::types::common::{FloatBits, IntegerBits, LogicalType};
use menura_contracts::types::query::{Direction, NullsOrder};
use menura_expressions::typing::{
    Aggregates, ExpressionType, Stop, Typed, TypingScope, type_expression,
};
use menura_model::expression::{
    AggregateCall, Expression, Reference, ScalarFunction, SimpleAggregate,
};
use menura_representations::logical_plan::{
    Operation, OutputSchema, PlanNode, SchemaColumn, SortItem, WindowFrame, WindowFunction,
    WindowFunctionColumn,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::{Origin, QueryLocation};

use crate::columns::column_reference;
use crate::error::{InvariantViolation, PlanError};

/// A window function over the columns of an input, each named by its position.
#[derive(Debug, Clone)]
pub struct WindowRequest {
    /// The name of the column it adds.
    pub name: ColumnName,
    /// The function.
    pub function: WindowFunction,
    /// Its arguments, in order.
    pub arguments: Vec<WindowArgument>,
    /// The positions of the columns of its `PARTITION BY`.
    pub partition: Vec<usize>,
    /// The positions of the columns of its `ORDER BY`, each with its direction and the
    /// placement of NULLs.
    pub order: Vec<(usize, Direction, NullsOrder)>,
    /// Its frame; `None` for the default of standard SQL.
    pub frame: Option<WindowFrame>,
    /// Where its function name is written.
    pub origin: QueryLocation,
}

/// An argument of a window function.
#[derive(Debug, Clone)]
pub enum WindowArgument {
    /// The column of the input at this position.
    Column(usize),
    /// An expression that reads nothing.
    Constant(Expression),
}

/// `input` followed by a `WindowFunctions` node that computes `windows`, each adding its
/// column after the columns of `input`; `input` itself when there is none.
///
/// # Errors
///
/// An internal error for a window function that reads a column `input` does not have or that
/// cannot be typed.
pub fn window_functions(input: PlanNode, windows: &[WindowRequest]) -> Result<PlanNode, PlanError> {
    let Some(first) = windows.first() else {
        return Ok(input);
    };
    let origin = Origin::Query(first.origin.clone());
    let mut columns = input.schema().columns().to_vec();
    let mut functions = Vec::with_capacity(windows.len());
    for window in windows {
        let (function, column) = function_column(&input, window).ok_or_else(|| {
            PlanError::invariant(
                InvariantViolation::UntypedWindowFunction,
                &Origin::Query(window.origin.clone()),
            )
        })?;
        functions.push(function);
        columns.push(column);
    }
    PlanNode::new(
        Operation::WindowFunctions {
            input: Box::new(input),
            functions,
        },
        OutputSchema::new(columns),
        origin,
    )
    .map_err(PlanError::from)
}

/// The function `window` computes over `input`, and the column it adds.
fn function_column(
    input: &PlanNode,
    window: &WindowRequest,
) -> Option<(WindowFunctionColumn, SchemaColumn)> {
    let columns = input.schema().columns();
    let arguments = window
        .arguments
        .iter()
        .map(|argument| typed_argument(columns, argument))
        .collect::<Option<Vec<_>>>()?;
    let column_name = |position: &usize| Some(columns.get(*position)?.name.clone());
    let partition = window
        .partition
        .iter()
        .map(column_name)
        .collect::<Option<Vec<_>>>()?;
    let order = window
        .order
        .iter()
        .map(|(position, direction, nulls)| {
            Some(SortItem {
                column: column_name(position)?,
                direction: *direction,
                nulls: *nulls,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let (logical_type, nullable) = result_type(window.function, &arguments)?;
    let function = WindowFunctionColumn {
        name: window.name.clone(),
        function: window.function,
        arguments: arguments
            .into_iter()
            .map(|(expression, _)| expression)
            .collect(),
        partition,
        order,
        frame: window.frame,
    };
    let column = SchemaColumn {
        name: window.name.clone(),
        logical_type,
        nullable,
    };
    Some((function, column))
}

/// The expression of `argument` over `columns`, the columns of the input, and its type.
fn typed_argument(
    columns: &[SchemaColumn],
    argument: &WindowArgument,
) -> Option<(Expression, Typed)> {
    match argument {
        WindowArgument::Column(position) => {
            let column = columns.get(*position)?;
            let typed = Typed {
                value_type: ExpressionType::Value(column.logical_type.clone()),
                nullable: column.nullable,
            };
            Some((column_reference(column.name.as_str()).ok()?, typed))
        }
        WindowArgument::Constant(expression) => {
            Some((expression.clone(), constant_type(expression)?))
        }
    }
}

/// The type of `expression`, which reads nothing.
fn constant_type(expression: &Expression) -> Option<Typed> {
    let resolve = |_: &Reference| Err(Stop::ReportedElsewhere);
    let scope = TypingScope::new(&resolve, Aggregates::NotAllowed);
    type_expression(expression, &scope).ok()
}

/// The type of the result of `function` over `arguments`, each with its type, and whether it
/// can be NULL (SQN-6.5).
fn result_type(
    function: WindowFunction,
    arguments: &[(Expression, Typed)],
) -> Option<(LogicalType, bool)> {
    let big_integer = LogicalType::Integer {
        bits: IntegerBits::SixtyFour,
        signed: true,
    };
    match function {
        WindowFunction::RowNumber
        | WindowFunction::Rank
        | WindowFunction::DenseRank
        | WindowFunction::Ntile(_)
        | WindowFunction::Count
        | WindowFunction::CountRows => Some((big_integer, false)),
        WindowFunction::PercentRank | WindowFunction::CumeDist => Some((
            LogicalType::Float {
                bits: FloatBits::SixtyFour,
            },
            false,
        )),
        WindowFunction::Lag(_) | WindowFunction::Lead(_) => Some((case_type(arguments)?, true)),
        WindowFunction::FirstValue | WindowFunction::LastValue | WindowFunction::NthValue(_) => {
            match &arguments.first()?.1.value_type {
                ExpressionType::Value(logical) => Some((logical.clone(), true)),
                ExpressionType::Null => None,
            }
        }
        WindowFunction::Sum | WindowFunction::Avg | WindowFunction::Min | WindowFunction::Max => {
            Some((aggregate_type(function, &arguments.first()?.1)?, true))
        }
    }
}

/// The type of the value of `LAG` or `LEAD` and its default, `arguments`: the type of
/// `COALESCE` over them, which is the `CASE` rule, a literal taking the type of the value
/// (SQN-6.1).
fn case_type(arguments: &[(Expression, Typed)]) -> Option<LogicalType> {
    let call = Expression::Function {
        function: ScalarFunction::Coalesce,
        arguments: arguments
            .iter()
            .map(|(expression, _)| expression.clone())
            .collect(),
    };
    let resolve = |reference: &Reference| {
        arguments
            .iter()
            .find(|(expression, _)| {
                matches!(expression, Expression::Reference(known) if known == reference)
            })
            .map(|(_, typed)| typed.clone())
            .ok_or(Stop::ReportedElsewhere)
    };
    let scope = TypingScope::new(&resolve, Aggregates::NotAllowed);
    match type_expression(&call, &scope).ok()?.value_type {
        ExpressionType::Value(logical) => Some(logical),
        ExpressionType::Null => None,
    }
}

/// The type E0F gives the aggregate `function` over a value of type `argument` (SQN-6.5).
fn aggregate_type(function: WindowFunction, argument: &Typed) -> Option<LogicalType> {
    let aggregate = match function {
        WindowFunction::Sum => SimpleAggregate::Sum,
        WindowFunction::Avg => SimpleAggregate::Average,
        WindowFunction::Min => SimpleAggregate::Minimum,
        _ => SimpleAggregate::Maximum,
    };
    let value = column_reference("value").ok()?;
    let call = Expression::Aggregate {
        call: AggregateCall::Simple {
            function: aggregate,
            argument: Box::new(value),
        },
        filter: None,
    };
    let resolve = |_: &Reference| Ok(argument.clone());
    let scope = TypingScope::new(&resolve, Aggregates::Allowed);
    match type_expression(&call, &scope).ok()?.value_type {
        ExpressionType::Value(logical) => Some(logical),
        ExpressionType::Null => None,
    }
}
