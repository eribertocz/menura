//! The column types of a set operation (SQN-5.2): its operands have the same number of
//! columns, and the columns at each position the same logical type or two numeric types,
//! combined by the `CASE` rule of E0F-5a.

use menura_contracts::types::common::LogicalType;
use menura_expressions::typing::{
    Aggregates, ExpressionType, Stop, Typed, TypingScope, describe, type_expression,
};
use menura_model::expression::{Expression, Identifier, Reference, ScalarFunction};
use menura_representations::logical_plan::SetOperator;
use menura_representations::origin::QueryLocation;

use crate::error::{BindCode, BindDiagnostic, BindError};

/// The type of each column of the set operation `operator`, written at `origin`, whose
/// operands have the column types `left` and `right`, in order.
///
/// # Errors
///
/// `EQRY-17` naming the operator and the first column position that fails: a position that
/// one operand does not have, or two types that are neither equal nor both numeric with a
/// `CASE` type.
pub fn set_operation_types(
    operator: SetOperator,
    all: bool,
    origin: &QueryLocation,
    left: &[&LogicalType],
    right: &[&LogicalType],
) -> Result<Vec<LogicalType>, BindError> {
    let mismatch = |position: usize, problem: &str| -> BindError {
        BindDiagnostic::new(
            BindCode::SetOperandMismatch,
            format!(
                "the operands of {}{} differ at column {position}: {problem}",
                operator.keyword(),
                if all { " ALL" } else { "" }
            ),
            origin,
        )
        .into()
    };
    let mut types = Vec::with_capacity(left.len());
    for (index, (left_type, right_type)) in left.iter().zip(right).enumerate() {
        let combined = if left_type == right_type {
            Some((*left_type).clone())
        } else if is_numeric(left_type) && is_numeric(right_type) {
            case_type(left_type, right_type)
        } else {
            None
        };
        let problem = || {
            format!(
                "{} and {} have no common type",
                describe(&ExpressionType::Value((*left_type).clone())),
                describe(&ExpressionType::Value((*right_type).clone()))
            )
        };
        types.push(combined.ok_or_else(|| mismatch(index.saturating_add(1), &problem()))?);
    }
    if left.len() != right.len() {
        let position = left.len().min(right.len()).saturating_add(1);
        return Err(mismatch(
            position,
            &format!(
                "the left operand has {} columns and the right one {}",
                left.len(),
                right.len()
            ),
        ));
    }
    Ok(types)
}

/// Whether `logical` is a numeric type.
fn is_numeric(logical: &LogicalType) -> bool {
    matches!(
        logical,
        LogicalType::Integer { .. } | LogicalType::Decimal { .. } | LogicalType::Float { .. }
    )
}

/// The type the `CASE` rule (E0F-5a) gives to a value of type `left` and one of type `right`:
/// the type of `COALESCE` over them, which E0F types by that rule; `None` when there is none.
fn case_type(left: &LogicalType, right: &LogicalType) -> Option<LogicalType> {
    let reference = |name: &str| {
        Some(Expression::Reference(Reference {
            qualifier: None,
            name: Identifier::delimited(name)?,
        }))
    };
    let call = Expression::Function {
        function: ScalarFunction::Coalesce,
        arguments: vec![reference("left")?, reference("right")?],
    };
    let resolve = |reference: &Reference| {
        let logical = match reference.name.text() {
            "left" => left,
            _ => right,
        };
        Ok::<Typed, Stop>(Typed {
            value_type: ExpressionType::Value(logical.clone()),
            nullable: true,
        })
    };
    let scope = TypingScope::new(&resolve, Aggregates::NotAllowed);
    match type_expression(&call, &scope).ok()?.value_type {
        ExpressionType::Value(logical) => Some(logical),
        ExpressionType::Null => None,
    }
}
