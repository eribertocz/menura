//! Integer arithmetic in the 128-bit integer of E0F-5a, whatever `DuckDB` infers.

use menura_contracts::types::common::{IntegerBits, LogicalType};
use menura_model::expression::{BinaryOperator, Expression};

use super::ExpressionWriter;
use super::conditionals::cast_to;
use super::operators::operator_sql;
use crate::error::GenerateError;

impl ExpressionWriter<'_, '_> {
    /// `l op r`; when E0F-5a makes the result a 128-bit integer, both operands are cast to
    /// `HUGEINT` first, so `DuckDB` computes it without overflowing a narrower type.
    pub(super) fn arithmetic(
        &mut self,
        expression: &Expression,
        operator: BinaryOperator,
        left: &Expression,
        right: &Expression,
    ) -> Result<String, GenerateError> {
        let huge = self.is_huge_integer(expression);
        let left = self.arithmetic_operand(left, huge)?;
        let right = self.arithmetic_operand(right, huge)?;
        Ok(infix(&left, operator_sql(operator), &right))
    }

    /// `-x`; an integer is widened to `HUGEINT` first (E0F-5a).
    pub(super) fn negation(
        &mut self,
        expression: &Expression,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        let huge = self.is_huge_integer(expression);
        let operand = self.arithmetic_operand(operand, huge)?;
        Ok(negated(&operand))
    }

    /// An operand of arithmetic: widened to `HUGEINT` when the result is `huge`, between
    /// parentheses when it is an operator.
    fn arithmetic_operand(
        &mut self,
        operand: &Expression,
        huge: bool,
    ) -> Result<String, GenerateError> {
        if huge {
            self.widened(operand)
        } else {
            self.operand(operand)
        }
    }

    /// `operand` cast to `HUGEINT`, unless it already is one.
    pub(super) fn widened(&mut self, operand: &Expression) -> Result<String, GenerateError> {
        if self.is_huge_integer(operand) {
            return self.operand(operand);
        }
        let operand = self.write(operand)?;
        Ok(cast_to(&operand, "HUGEINT"))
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
