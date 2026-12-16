//! E0F-3.1: a numeric comparison whose comparison type cannot hold the value of a literal
//! operand is `E0F-03`, so that the compiler never emits a cast the engine cannot perform.

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{Expression, Literal, UnaryOperator};

use super::arithmetic::{Arithmetic, arithmetic};
use super::code::TypingCode;
use super::stop::{Outcome, Stop};
use super::value_type::{Typed, numeric};

/// Checks that the type in which `left` and `right` are compared, the type E0F-5a gives their
/// `-`, holds the value of each of them that is a number literal. Operands that are not both
/// numeric, and the literal `NULL`, are left to the other comparison checks.
///
/// # Errors
///
/// `E0F-03` when a literal operand has more integer or fraction digits than that type holds.
pub(super) fn check_literal_operands(
    (left, left_type): (&Expression, &Typed),
    (right, right_type): (&Expression, &Typed),
) -> Outcome<()> {
    let kind = |typed: &Typed| typed.logical().and_then(numeric);
    let (Some(left_kind), Some(right_kind)) = (kind(left_type), kind(right_type)) else {
        return Ok(());
    };
    let Ok(LogicalType::Decimal { precision, scale }) =
        arithmetic(Arithmetic::AddSubtractModulo, left_kind, right_kind)
    else {
        // A 128-bit integer holds every exact literal, and a float every finite one.
        return Ok(());
    };
    for operand in [left, right] {
        let Some((integer_digits, fraction_digits)) = literal_digits(operand) else {
            continue;
        };
        let room = usize::from(precision.saturating_sub(scale));
        if integer_digits > room || fraction_digits > usize::from(scale) {
            return Err(Stop::Problem {
                code: TypingCode::IncompatibleTypes,
                message: format!(
                    "the literal with {integer_digits} integer and {fraction_digits} fraction \
                     digits does not fit decimal({precision},{scale}), the type in which it is \
                     compared; a CAST of the other operand to a wider type compares it"
                ),
                literal: Some(std::ptr::from_ref(number_literal(operand)).addr()),
            });
        }
    }
    Ok(())
}

/// The significant integer digits and the fraction digits of an exact number literal,
/// possibly signed; `None` for any other expression.
fn literal_digits(expression: &Expression) -> Option<(usize, usize)> {
    match expression {
        Expression::Literal(Literal::Integer(number)) => {
            Some((significant_length(number.digits()), 0))
        }
        Expression::Literal(Literal::Decimal(number)) => Some((
            significant_length(number.integer_digits()),
            number.fraction_digits().len(),
        )),
        Expression::Unary {
            operator: UnaryOperator::Minus | UnaryOperator::Plus,
            operand,
        } => literal_digits(operand),
        _ => None,
    }
}

/// The number literal of `expression`, an exact number literal possibly signed.
fn number_literal(expression: &Expression) -> &Expression {
    match expression {
        Expression::Unary { operand, .. } => number_literal(operand),
        _ => expression,
    }
}

/// The number of digits of `digits` without its leading zeros.
fn significant_length(digits: &str) -> usize {
    digits.trim_start_matches('0').len()
}

#[cfg(test)]
mod tests {
    use menura_model::expression::Reference;

    use crate::parse;
    use crate::typing::{Aggregates, Stop, Typed, TypingScope, decimal, type_expression};

    /// The literal position of the problem of `text`, where every reference is decimal(38,2).
    fn located_literal(text: &str) -> Option<usize> {
        let resolve =
            |_: &Reference| -> Result<Typed, Stop> { Ok(Typed::value(decimal(38, 2), false)) };
        let scope = TypingScope::new(&resolve, Aggregates::NotAllowed);
        match type_expression(&parse(text).unwrap(), &scope) {
            Err(Stop::Problem { literal, .. }) => literal,
            other => panic!("{text} must fail, not {other:?}"),
        }
    }

    #[test]
    fn e0f_3_1_the_problem_is_located_at_the_literal() {
        let wide = "1".repeat(38);
        assert_eq!(located_literal(&format!("a < {wide}")), Some(0));
        assert_eq!(
            located_literal(&format!("a > 1 AND (b < 2.5 OR c = -{wide})")),
            Some(2)
        );
        assert_eq!(
            located_literal(&format!("CAST(a AS DECIMAL(10, 2)) IN (3, {wide})")),
            Some(1)
        );
    }
}
