//! Types operators, `CASE` and the comparisons of E0F-2.2.

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{BinaryOperator, CaseBranch, Expression, UnaryOperator};

use super::arithmetic::{Arithmetic, arithmetic, widened};
use super::conversion::common_type;
use super::literal_range::check_literal_operands;
use super::stop::{Outcome, Stop, incompatible, untyped_null};
use super::typer::{TypingScope, any_nullable, expect_numeric, expect_text};
use super::value_type::{ExpressionType, Typed, describe};

impl TypingScope<'_> {
    /// The type of an operator expression or a `CASE`.
    ///
    /// Each construct is typed by a step of its own, so that each level of a nested expression
    /// takes little stack (E0F-2.2).
    pub(super) fn operator(&self, expression: &Expression) -> Outcome<Typed> {
        match expression {
            Expression::Unary { operator, operand } => self.unary(*operator, operand),
            Expression::Binary {
                operator,
                left,
                right,
            } => self.binary(*operator, left, right),
            Expression::IsNull { operand, .. } => self.is_null(operand),
            Expression::IsDistinctFrom { left, right, .. } => self.distinct_from(left, right),
            Expression::InList { operand, list, .. } => self.in_list(operand, list),
            Expression::Between {
                operand, low, high, ..
            } => self.compared(operand, &[low, high]),
            Expression::Like {
                operand, pattern, ..
            } => self.like(operand, pattern),
            Expression::Case {
                operand,
                branches,
                otherwise,
            } => self.case(operand.as_deref(), branches, otherwise.as_deref()),
            _ => Err(Stop::ReportedElsewhere),
        }
    }

    fn is_null(&self, operand: &Expression) -> Outcome<Typed> {
        self.type_of(operand)?;
        Ok(Typed::value(LogicalType::Boolean, false))
    }

    fn distinct_from(&self, left: &Expression, right: &Expression) -> Outcome<Typed> {
        self.compared(left, &[right])?;
        Ok(Typed::value(LogicalType::Boolean, false))
    }

    fn in_list(&self, operand: &Expression, list: &[Expression]) -> Outcome<Typed> {
        let values: Vec<&Expression> = list.iter().collect();
        self.compared(operand, &values)
    }

    /// `operand` compared with each of `values` (E0F-3.1): a boolean, NULL when any operand
    /// is. A comparison has one value; one `[NOT] IN` or `[NOT] BETWEEN` compares all its
    /// operands in one common type.
    fn compared(&self, operand: &Expression, values: &[&Expression]) -> Outcome<Typed> {
        let expressions = [&[operand], values].concat();
        let operands = self.types_of_all(&expressions)?;
        let typed = comparison(&operands)?;
        let pairs: Vec<(&Expression, &Typed)> =
            expressions.iter().copied().zip(operands.iter()).collect();
        check_literal_operands(&pairs)?;
        Ok(typed)
    }

    fn like(&self, operand: &Expression, pattern: &Expression) -> Outcome<Typed> {
        let operands = self.types_of_all(&[operand, pattern])?;
        for typed in &operands {
            expect_text(typed, "an operand of LIKE and ILIKE")?;
        }
        Ok(Typed::value(LogicalType::Boolean, any_nullable(&operands)))
    }

    /// The types of `expressions`, in order.
    pub(super) fn types_of_all(&self, expressions: &[&Expression]) -> Outcome<Vec<Typed>> {
        let mut types = Vec::with_capacity(expressions.len());
        for expression in expressions {
            types.push(self.type_of(expression)?);
        }
        Ok(types)
    }

    fn unary(&self, operator: UnaryOperator, operand: &Expression) -> Outcome<Typed> {
        if operator == UnaryOperator::Not {
            let nullable = self.condition(operand, "the operand of NOT")?;
            return Ok(Typed::value(LogicalType::Boolean, nullable));
        }
        let typed = self.type_of(operand)?;
        let role = "the operand of a sign";
        let Some(kind) = expect_numeric(&typed, role)? else {
            return untyped_null(role);
        };
        let value_type = typed.logical().cloned().ok_or(Stop::ReportedElsewhere)?;
        let value_type = match operator {
            UnaryOperator::Minus => widened(kind, &value_type),
            UnaryOperator::Plus | UnaryOperator::Not => value_type,
        };
        Ok(Typed::value(value_type, typed.nullable))
    }

    fn binary(
        &self,
        operator: BinaryOperator,
        left: &Expression,
        right: &Expression,
    ) -> Outcome<Typed> {
        match operator {
            BinaryOperator::And | BinaryOperator::Or => self.logical(left, right),
            BinaryOperator::Add | BinaryOperator::Subtract | BinaryOperator::Modulo => {
                self.arithmetic(operator, Arithmetic::AddSubtractModulo, left, right)
            }
            BinaryOperator::Multiply => {
                self.arithmetic(operator, Arithmetic::Multiply, left, right)
            }
            BinaryOperator::Divide => self.arithmetic(operator, Arithmetic::Divide, left, right),
            BinaryOperator::Concatenate => self.concatenation(left, right),
            _ => self.compared(left, &[right]),
        }
    }

    /// `left AND right` or `left OR right`.
    fn logical(&self, left: &Expression, right: &Expression) -> Outcome<Typed> {
        let left = self.condition(left, "an operand of AND and OR")?;
        let right = self.condition(right, "an operand of AND and OR")?;
        Ok(Typed::value(LogicalType::Boolean, left || right))
    }

    /// `left || right`.
    fn concatenation(&self, left: &Expression, right: &Expression) -> Outcome<Typed> {
        let operands = self.types_of_all(&[left, right])?;
        for typed in &operands {
            expect_text(typed, "an operand of ||")?;
        }
        Ok(Typed::value(LogicalType::Text, any_nullable(&operands)))
    }

    /// `left operator right`, an arithmetic `operation`.
    fn arithmetic(
        &self,
        operator: BinaryOperator,
        operation: Arithmetic,
        left: &Expression,
        right: &Expression,
    ) -> Outcome<Typed> {
        let operands = self.types_of_all(&[left, right])?;
        let value_type = arithmetic_type(operation, &operands)?;
        // Division and modulo by zero yield NULL (E0F-6.1, E0F-10.3).
        let by_zero = matches!(operator, BinaryOperator::Divide | BinaryOperator::Modulo);
        Ok(Typed::value(value_type, by_zero || any_nullable(&operands)))
    }

    fn case(
        &self,
        operand: Option<&Expression>,
        branches: &[CaseBranch],
        otherwise: Option<&Expression>,
    ) -> Outcome<Typed> {
        let compared = operand.map(|operand| self.type_of(operand)).transpose()?;
        let mut results = Vec::new();
        for branch in branches {
            match &compared {
                Some(compared) => {
                    let value = self.type_of(&branch.condition)?;
                    comparable(&[compared.clone(), value.clone()])?;
                    if let Some(operand) = operand {
                        check_literal_operands(&[
                            (operand, compared),
                            (&branch.condition, &value),
                        ])?;
                    }
                }
                None => {
                    self.condition(&branch.condition, "a WHEN condition")?;
                }
            }
            results.push(self.type_of(&branch.result)?);
        }
        if let Some(otherwise) = otherwise {
            results.push(self.type_of(otherwise)?);
        }
        let value_type = case_rule(&results, "the results of CASE")?;
        let nullable = otherwise.is_none() || any_nullable(&results);
        Ok(Typed {
            value_type,
            nullable,
        })
    }
}

/// The type of an arithmetic operation over `operands` (E0F-5a).
pub(super) fn arithmetic_type(operation: Arithmetic, operands: &[Typed]) -> Outcome<LogicalType> {
    let [left, right] = operands else {
        return Err(Stop::ReportedElsewhere);
    };
    let role = "an operand of arithmetic";
    let left = expect_numeric(left, role)?;
    let right = expect_numeric(right, role)?;
    // The literal `NULL` takes the type of the other operand (E0F-3.2).
    match (left.or(right), right.or(left)) {
        (Some(left), Some(right)) => arithmetic(operation, left, right),
        _ => untyped_null(role),
    }
}

/// The CASE rule over `typed` (E0F-5a): `E0F-03` when no type receives every other, or when
/// every operand is the literal `NULL` (E0F-3.2).
pub(super) fn case_rule(operands: &[Typed], role: &str) -> Outcome<ExpressionType> {
    let types: Vec<&ExpressionType> = operands.iter().map(|typed| &typed.value_type).collect();
    match common_type(&types) {
        Some(ExpressionType::Null) => untyped_null(role),
        Some(found) => Ok(found),
        None => incompatible(no_common_type(role, &types)),
    }
}

/// Checks the operands of a comparison, `[NOT] IN`, `[NOT] BETWEEN`, `IS [NOT] DISTINCT FROM`,
/// or a `WHEN` value of a simple `CASE` with its operand (E0F-3.1): numeric operands of any
/// kinds are accepted, and any others need one type that receives every other implicitly (the
/// CASE rule).
pub(super) fn comparable(operands: &[Typed]) -> Outcome<()> {
    if all_numeric(operands) {
        return Ok(());
    }
    let types: Vec<&ExpressionType> = operands.iter().map(|typed| &typed.value_type).collect();
    match common_type(&types) {
        Some(_) => Ok(()),
        None => incompatible(no_common_type("the compared values", &types)),
    }
}

/// Whether every operand is numeric or the literal `NULL`.
fn all_numeric(operands: &[Typed]) -> bool {
    operands
        .iter()
        .all(|typed| expect_numeric(typed, "").is_ok())
}

fn no_common_type(role: &str, types: &[&ExpressionType]) -> String {
    let names: Vec<String> = types
        .iter()
        .map(|value_type| describe(value_type))
        .collect();
    format!(
        "{role} have no common type without CAST: {}",
        names.join(", ")
    )
}

/// A comparison of `operands`: boolean, NULL when any operand is.
fn comparison(operands: &[Typed]) -> Outcome<Typed> {
    comparable(operands)?;
    Ok(Typed::value(LogicalType::Boolean, any_nullable(operands)))
}
