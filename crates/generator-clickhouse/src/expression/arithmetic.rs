//! Arithmetic in the integer types of E0F-5a, checked so that it never wraps around (E6-7.9).

use menura_contracts::types::common::{IntegerBits, LogicalType};
use menura_model::expression::{BinaryOperator, Expression};

use super::ExpressionWriter;
use super::functions::call_of;
use super::operators::operator_sql;
use crate::error::GenerateError;

impl ExpressionWriter<'_, '_> {
    /// `l op r`. When E0F-5a makes the result an integer, the operation is computed in
    /// `Int256`, which holds every result of two 128-bit operands, and the result is checked
    /// into its type, so that a value that does not fit raises an error instead of wrapping
    /// around (E6-7.9).
    pub(super) fn arithmetic(
        &mut self,
        expression: &Expression,
        operator: BinaryOperator,
        left: &Expression,
        right: &Expression,
    ) -> Result<String, GenerateError> {
        if let Some(result_type) = self.integer_result(expression) {
            return self.integer_arithmetic(operator, left, right, &result_type);
        }
        let left = self.operand(left)?;
        let right = self.operand(right)?;
        Ok(infix(&left, operator_sql(operator), &right))
    }

    /// `l op r` computed in `Int256` and checked into `result_type` (E6-7.9).
    fn integer_arithmetic(
        &mut self,
        operator: BinaryOperator,
        left: &Expression,
        right: &Expression,
        result_type: &LogicalType,
    ) -> Result<String, GenerateError> {
        let left = self.widened(left)?;
        let right = self.widened(right)?;
        self.cast_value(&infix(&left, operator_sql(operator), &right), result_type)
    }

    /// `-x`; an integer is negated in `Int256` and checked into its type (E6-7.9).
    pub(super) fn negation(
        &mut self,
        expression: &Expression,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        if let Some(result_type) = self.integer_result(expression) {
            let value = self.widened(operand)?;
            return self.cast_value(&negated(&value), &result_type);
        }
        let operand = self.operand(operand)?;
        Ok(negated(&operand))
    }

    /// The type of `expression` when it is an integer.
    fn integer_result(&self, expression: &Expression) -> Option<LogicalType> {
        self.known_type(expression)
            .filter(|logical_type| matches!(logical_type, LogicalType::Integer { .. }))
    }

    /// `operand` cast to `Int256`, which holds every intermediate result of 128-bit operands; the
    /// result is checked into its type afterwards (E6-7.9).
    pub(super) fn widened(&mut self, operand: &Expression) -> Result<String, GenerateError> {
        let operand = self.write(operand)?;
        Ok(call_of("toInt256", &operand))
    }

    pub(super) fn is_huge_integer(&self, expression: &Expression) -> bool {
        self.known_type(expression)
            == Some(LogicalType::Integer {
                bits: IntegerBits::OneHundredTwentyEight,
                signed: true,
            })
    }
}

/// `left symbol right`.
pub(super) fn infix(left: &str, symbol: &str, right: &str) -> String {
    format!("{left} {symbol} {right}")
}

/// `-operand`.
fn negated(operand: &str) -> String {
    format!("-{operand}")
}
