//! Writes the nodes of a model expression as `ClickHouse` SQL: [`ClickHouse`]'s part of the
//! expression writer of the generator, which walks the expression and calls one method per
//! node (E6-4.4–E6-4.10).

mod aggregate;
mod arithmetic;
mod comparisons;
mod conditionals;
mod current;
mod dates;
#[cfg(test)]
mod derived_division_tests;
mod functions;
mod numbers;
mod operators;
mod recomposition;
mod text;
mod time;

use std::ops::{Deref, DerefMut};

use menura_generator::{DialectExpressions, ExpressionWriter, GenerateError};
use menura_model::expression::{
    AggregateCall, BinaryOperator, CaseBranch, CastTarget, DateUnit, Expression, ExtractPart,
    LikeCase, ScalarFunction, UnaryOperator,
};
use menura_representations::logical_plan::Recomposition;

use crate::dialect::ClickHouse;

/// The expression writer of the generator, with the `ClickHouse` spelling of each node as its
/// methods.
pub(crate) struct Writer<'call, 'input, 'statement>(
    &'call mut ExpressionWriter<'input, 'statement>,
);

impl<'input, 'statement> Deref for Writer<'_, 'input, 'statement> {
    type Target = ExpressionWriter<'input, 'statement>;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

impl DerefMut for Writer<'_, '_, '_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0
    }
}

impl DialectExpressions for ClickHouse {
    fn unary(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        expression: &Expression,
        operator: UnaryOperator,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        Writer(writer).unary(expression, operator, operand)
    }

    fn binary(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        expression: &Expression,
        operator: BinaryOperator,
        left: &Expression,
        right: &Expression,
    ) -> Result<String, GenerateError> {
        Writer(writer).binary(expression, operator, left, right)
    }

    fn is_null(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        operand: &Expression,
        negated: bool,
    ) -> Result<String, GenerateError> {
        Writer(writer).is_null(operand, negated)
    }

    fn is_distinct_from(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        left: &Expression,
        right: &Expression,
        negated: bool,
    ) -> Result<String, GenerateError> {
        Writer(writer).is_distinct_from(left, right, negated)
    }

    fn in_list(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        operand: &Expression,
        list: &[Expression],
        negated: bool,
    ) -> Result<String, GenerateError> {
        Writer(writer).in_list(operand, list, negated)
    }

    fn between(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        operand: &Expression,
        low: &Expression,
        high: &Expression,
        negated: bool,
    ) -> Result<String, GenerateError> {
        Writer(writer).between(operand, low, high, negated)
    }

    fn case(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        operand: Option<&Expression>,
        branches: &[CaseBranch],
        otherwise: Option<&Expression>,
    ) -> Result<String, GenerateError> {
        Writer(writer).case(operand, branches, otherwise)
    }

    fn cast_expression(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        operand: &Expression,
        target: CastTarget,
    ) -> Result<String, GenerateError> {
        Writer(writer).cast(operand, target)
    }

    fn date_trunc(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        unit: DateUnit,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        Writer(writer).date_trunc(unit, operand)
    }

    fn like(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        operand: &Expression,
        pattern: &Expression,
        case: LikeCase,
        negated: bool,
    ) -> Result<String, GenerateError> {
        Writer(writer).like(operand, pattern, case, negated)
    }

    fn extract(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        expression: &Expression,
        part: ExtractPart,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        Writer(writer).extract(expression, part, operand)
    }

    fn date_add(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        expression: &Expression,
        unit: DateUnit,
        amount: &Expression,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        Writer(writer).date_add(expression, unit, amount, operand)
    }

    fn date_diff(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        expression: &Expression,
        unit: DateUnit,
        start: &Expression,
        end: &Expression,
    ) -> Result<String, GenerateError> {
        Writer(writer).date_diff(expression, unit, start, end)
    }

    fn function(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        expression: &Expression,
        function: ScalarFunction,
        arguments: &[Expression],
    ) -> Result<String, GenerateError> {
        Writer(writer).function(expression, function, arguments)
    }

    fn current_date(&self, writer: &mut ExpressionWriter<'_, '_>) -> Result<String, GenerateError> {
        Writer(writer).current_date()
    }

    fn current_instant(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        _expression: &Expression,
    ) -> Result<String, GenerateError> {
        Err(Writer(writer).current_instant())
    }

    fn aggregate(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        call: &AggregateCall,
        filter: Option<&Expression>,
    ) -> Result<String, GenerateError> {
        Writer(writer).aggregate(call, filter)
    }

    fn recomposed(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        call: &AggregateCall,
        filter: Option<&Expression>,
        recomposition: &Recomposition,
    ) -> Result<String, GenerateError> {
        Writer(writer).recomposed(call, filter, recomposition)
    }
}
