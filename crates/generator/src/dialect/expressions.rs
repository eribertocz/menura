//! The expressions of a dialect (E6-4.4–E6-4.10, E6-7): each node of a model expression that
//! the dialect spells its own way. [`ExpressionWriter`] walks the expression and calls one of
//! these methods per node; each writes its operands back through the writer.

use menura_model::expression::{
    AggregateCall, BinaryOperator, CaseBranch, CastTarget, DateUnit, Expression, ExtractPart,
    LikeCase, ScalarFunction, UnaryOperator,
};
use menura_representations::logical_plan::Recomposition;

use crate::error::GenerateError;
use crate::expression::ExpressionWriter;

/// The writer every method writes through.
type Writer<'call, 'input, 'statement> = &'call mut ExpressionWriter<'input, 'statement>;

/// How a dialect writes each node of a model expression.
///
/// # Errors
///
/// Each method returns a [`GenerateError`] when the expression breaks the contract of the
/// stages before E6, or needs a value the dialect cannot express (E6-7.12).
pub trait DialectExpressions {
    /// A unary operation of `expression`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn unary(
        &self,
        writer: Writer<'_, '_, '_>,
        expression: &Expression,
        operator: UnaryOperator,
        operand: &Expression,
    ) -> Result<String, GenerateError>;

    /// A binary operation of `expression`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn binary(
        &self,
        writer: Writer<'_, '_, '_>,
        expression: &Expression,
        operator: BinaryOperator,
        left: &Expression,
        right: &Expression,
    ) -> Result<String, GenerateError>;

    /// `operand IS [NOT] NULL`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn is_null(
        &self,
        writer: Writer<'_, '_, '_>,
        operand: &Expression,
        negated: bool,
    ) -> Result<String, GenerateError>;

    /// `left IS [NOT] DISTINCT FROM right`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn is_distinct_from(
        &self,
        writer: Writer<'_, '_, '_>,
        left: &Expression,
        right: &Expression,
        negated: bool,
    ) -> Result<String, GenerateError>;

    /// `operand [NOT] IN (list)`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn in_list(
        &self,
        writer: Writer<'_, '_, '_>,
        operand: &Expression,
        list: &[Expression],
        negated: bool,
    ) -> Result<String, GenerateError>;

    /// `operand [NOT] BETWEEN low AND high`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn between(
        &self,
        writer: Writer<'_, '_, '_>,
        operand: &Expression,
        low: &Expression,
        high: &Expression,
        negated: bool,
    ) -> Result<String, GenerateError>;

    /// A `CASE` expression.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn case(
        &self,
        writer: Writer<'_, '_, '_>,
        operand: Option<&Expression>,
        branches: &[CaseBranch],
        otherwise: Option<&Expression>,
    ) -> Result<String, GenerateError>;

    /// A `CAST` of `operand` to `target`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn cast_expression(
        &self,
        writer: Writer<'_, '_, '_>,
        operand: &Expression,
        target: CastTarget,
    ) -> Result<String, GenerateError>;

    /// `date_trunc(unit, operand)`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn date_trunc(
        &self,
        writer: Writer<'_, '_, '_>,
        unit: DateUnit,
        operand: &Expression,
    ) -> Result<String, GenerateError>;

    /// `operand [NOT] LIKE pattern`, with the case rule `case`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn like(
        &self,
        writer: Writer<'_, '_, '_>,
        operand: &Expression,
        pattern: &Expression,
        case: LikeCase,
        negated: bool,
    ) -> Result<String, GenerateError>;

    /// The `part` of `operand`, the operand of `expression`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn extract(
        &self,
        writer: Writer<'_, '_, '_>,
        expression: &Expression,
        part: ExtractPart,
        operand: &Expression,
    ) -> Result<String, GenerateError>;

    /// `operand` plus `amount` units of `unit`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn date_add(
        &self,
        writer: Writer<'_, '_, '_>,
        expression: &Expression,
        unit: DateUnit,
        amount: &Expression,
        operand: &Expression,
    ) -> Result<String, GenerateError>;

    /// The number of `unit` boundaries from `start` to `end`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn date_diff(
        &self,
        writer: Writer<'_, '_, '_>,
        expression: &Expression,
        unit: DateUnit,
        start: &Expression,
        end: &Expression,
    ) -> Result<String, GenerateError>;

    /// A call of the scalar `function`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn function(
        &self,
        writer: Writer<'_, '_, '_>,
        expression: &Expression,
        function: ScalarFunction,
        arguments: &[Expression],
    ) -> Result<String, GenerateError>;

    /// The reference date (E0F-2.3).
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn current_date(&self, writer: Writer<'_, '_, '_>) -> Result<String, GenerateError>;

    /// The reference time or timestamp of `expression` (E0F-2.3).
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn current_instant(
        &self,
        writer: Writer<'_, '_, '_>,
        expression: &Expression,
    ) -> Result<String, GenerateError>;

    /// The aggregate `call` with its `filter`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn aggregate(
        &self,
        writer: Writer<'_, '_, '_>,
        call: &AggregateCall,
        filter: Option<&Expression>,
    ) -> Result<String, GenerateError>;

    /// A component of `call` recomposed as `recomposition` (SUM-3.1, E6-4.15).
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot write the expression or its operands break an invariant.
    fn recomposed(
        &self,
        writer: Writer<'_, '_, '_>,
        call: &AggregateCall,
        filter: Option<&Expression>,
        recomposition: &Recomposition,
    ) -> Result<String, GenerateError>;
}
