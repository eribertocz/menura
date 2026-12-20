//! Canonical text of predicates: `IS [NOT] NULL`, `IS [NOT] DISTINCT FROM`, `[NOT] IN`,
//! `[NOT] BETWEEN`, `[NOT] LIKE` and `[NOT] ILIKE`.

use std::fmt::{self, Display, Formatter};

use menura_model::expression::{BinaryOperator, Expression, LikeCase, UnaryOperator};

use super::{Canonical, Operand, not, write_expression};

/// The list of `[NOT] IN`: `(a, b, …)`, with every boolean item in parentheses, because the
/// list holds value expressions only (E0F-9.1).
struct InListItems<'tree>(&'tree [Expression]);

impl Display for InListItems<'_> {
    fn fmt(&self, output: &mut Formatter<'_>) -> fmt::Result {
        output.write_str("(")?;
        for (index, item) in self.0.iter().enumerate() {
            if index > 0 {
                output.write_str(", ")?;
            }
            if is_boolean_form(item) {
                write!(output, "({})", Canonical(item))?;
            } else {
                write_expression(output, item)?;
            }
        }
        output.write_str(")")
    }
}

/// Whether `expression` is written with a logical operator or a predicate, which only the
/// boolean level of the grammar reads.
fn is_boolean_form(expression: &Expression) -> bool {
    match expression {
        Expression::Unary { operator, .. } => *operator == UnaryOperator::Not,
        Expression::Binary { operator, .. } => !matches!(
            operator,
            BinaryOperator::Add
                | BinaryOperator::Subtract
                | BinaryOperator::Multiply
                | BinaryOperator::Divide
                | BinaryOperator::Modulo
                | BinaryOperator::Concatenate
        ),
        Expression::IsNull { .. }
        | Expression::IsDistinctFrom { .. }
        | Expression::InList { .. }
        | Expression::Between { .. }
        | Expression::Like { .. } => true,
        _ => false,
    }
}

/// `IS [NOT] NULL` and `IS [NOT] DISTINCT FROM`.
pub(super) fn write_null_test(output: &mut Formatter<'_>, expression: &Expression) -> fmt::Result {
    match expression {
        Expression::IsNull { operand, negated } => {
            write!(output, "{} IS {}NULL", Operand(operand), not(*negated))
        }
        Expression::IsDistinctFrom {
            left,
            right,
            negated,
        } => write!(
            output,
            "{} IS {}DISTINCT FROM {}",
            Operand(left),
            not(*negated),
            Operand(right)
        ),
        other => write_expression(output, other),
    }
}

/// `[NOT] IN`, `[NOT] BETWEEN`, `[NOT] LIKE` and `[NOT] ILIKE`.
pub(super) fn write_match_test(output: &mut Formatter<'_>, expression: &Expression) -> fmt::Result {
    match expression {
        Expression::InList {
            operand,
            list,
            negated,
        } => {
            write!(
                output,
                "{} {}IN {}",
                Operand(operand),
                not(*negated),
                InListItems(list)
            )
        }
        Expression::Between {
            operand,
            low,
            high,
            negated,
        } => write!(
            output,
            "{} {}BETWEEN {} AND {}",
            Operand(operand),
            not(*negated),
            Operand(low),
            Operand(high)
        ),
        Expression::Like {
            operand,
            pattern,
            case,
            negated,
        } => {
            let keyword = match case {
                LikeCase::Sensitive => "LIKE",
                LikeCase::Insensitive => "ILIKE",
            };
            write!(
                output,
                "{} {}{keyword} {}",
                Operand(operand),
                not(*negated),
                Operand(pattern)
            )
        }
        other => write_expression(output, other),
    }
}
