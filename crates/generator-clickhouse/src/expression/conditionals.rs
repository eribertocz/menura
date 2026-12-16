//! The conditional functions (E0F-10.4), each branch cast to the result type of the CASE rule
//! (E0F-5a).

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{Expression, ScalarFunction};

use super::ExpressionWriter;
use super::functions::call_of;
use crate::error::{GenerateError, InvariantViolation};

impl ExpressionWriter<'_, '_> {
    /// The call of a conditional `function`, before the cast to its result type `result`.
    pub(super) fn conditional_function(
        &mut self,
        function: ScalarFunction,
        arguments: &[Expression],
        result: &LogicalType,
    ) -> Result<String, GenerateError> {
        match function {
            ScalarFunction::If => self.if_call(arguments, result),
            ScalarFunction::Nvl2 => self.nvl2(arguments, result),
            ScalarFunction::Coalesce | ScalarFunction::IfNull => self.coalesce(arguments, result),
            ScalarFunction::Nullif => self.call("nullIf", arguments),
            ScalarFunction::ZeroIfNull => self.with_zero("coalesce", arguments),
            ScalarFunction::NullIfZero => self.with_zero("nullIf", arguments),
            _ => Err(self.error(InvariantViolation::MalformedFunctionCall)),
        }
    }

    fn if_call(
        &mut self,
        arguments: &[Expression],
        result: &LogicalType,
    ) -> Result<String, GenerateError> {
        let [condition, then, otherwise] = self.exactly(arguments)?;
        let condition = self.write(condition)?;
        let then = self.cast_branch(then, result)?;
        let otherwise = self.cast_branch(otherwise, result)?;
        Ok(case_when(&condition, &then, &otherwise))
    }

    fn nvl2(
        &mut self,
        arguments: &[Expression],
        result: &LogicalType,
    ) -> Result<String, GenerateError> {
        let [tested, present, absent] = self.exactly(arguments)?;
        let tested = self.operand(tested)?;
        let present = self.cast_branch(present, result)?;
        let absent = self.cast_branch(absent, result)?;
        Ok(case_when(&not_null(&tested), &present, &absent))
    }

    fn coalesce(
        &mut self,
        arguments: &[Expression],
        result: &LogicalType,
    ) -> Result<String, GenerateError> {
        let mut branches = Vec::with_capacity(arguments.len());
        for argument in arguments {
            branches.push(self.cast_branch(argument, result)?);
        }
        Ok(call_of("coalesce", &branches.join(", ")))
    }

    /// `name(x, 0)`.
    fn with_zero(&mut self, name: &str, arguments: &[Expression]) -> Result<String, GenerateError> {
        let [value] = self.exactly(arguments)?;
        let value = self.write(value)?;
        Ok(call_of(name, &format!("{value}, 0")))
    }

    /// `CAST(branch AS result)`.
    fn cast_branch(
        &mut self,
        branch: &Expression,
        result: &LogicalType,
    ) -> Result<String, GenerateError> {
        let value = self.write(branch)?;
        self.cast_value(&value, result)
    }
}

/// `CASE WHEN condition THEN then ELSE otherwise END`.
fn case_when(condition: &str, then: &str, otherwise: &str) -> String {
    format!("CASE WHEN {condition} THEN {then} ELSE {otherwise} END")
}

/// `tested IS NOT NULL`.
fn not_null(tested: &str) -> String {
    format!("{tested} IS NOT NULL")
}
