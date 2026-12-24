//! The condition of a `Join`: its key pairs compared for equality, each pair of different
//! types in their common type, with explicit casts on both sides (E6-4.13, E6-4.10).

use menura_contracts::types::common::LogicalType;
use menura_expressions::typing::{Aggregates, Outcome, Stop, Typed, TypingScope, type_expression};
use menura_model::expression::Reference;

use crate::dialect::Dialect;

/// One side of a key pair: its SQL and its logical type.
#[derive(Debug, Clone, Copy)]
pub struct KeySide<'key> {
    /// The SQL of the key column, such as `"menura_1_scan"."CUSTOMER_ID"`.
    pub sql: &'key str,
    /// Its logical type.
    pub logical_type: &'key LogicalType,
}

/// `left = right`, or `CAST(left AS T) = CAST(right AS T)` when the types differ, `T` the
/// common type of E0F-3.1, named as `dialect` names a value that may be NULL. `None` when the
/// two types have no common type or `T` has no name in `dialect`.
#[must_use]
pub fn key_equality(
    dialect: &dyn Dialect,
    left: KeySide<'_>,
    right: KeySide<'_>,
) -> Option<String> {
    key_comparison(dialect, left, right, |left, right| {
        format!("{left} = {right}")
    })
}

/// The null-safe equality of `left` and `right` in a join, as `dialect` writes it (E6-4.7,
/// E6-7.4), with the casts of [`key_equality`]: the equality of a `FullJoin`, under which NULL
/// values match (CHK-6.6).
#[must_use]
pub fn null_safe_key_equality(
    dialect: &dyn Dialect,
    left: KeySide<'_>,
    right: KeySide<'_>,
) -> Option<String> {
    key_comparison(dialect, left, right, |left, right| {
        dialect.join_not_distinct(left, right)
    })
}

fn key_comparison(
    dialect: &dyn Dialect,
    left: KeySide<'_>,
    right: KeySide<'_>,
    compare: impl Fn(&str, &str) -> String,
) -> Option<String> {
    if left.logical_type == right.logical_type {
        return Some(compare(left.sql, right.sql));
    }
    let common = comparison_type(left.logical_type, right.logical_type)?;
    let name = dialect.nullable_type_name(&common)?;
    Some(compare(
        &format!("CAST({} AS {name})", left.sql),
        &format!("CAST({} AS {name})", right.sql),
    ))
}

/// The type in which a value of type `left` and one of type `right` are compared (E0F-3.1):
/// for two numeric types, the type E0F-5a gives their `-`; otherwise the CASE rule of E0F-5a.
/// Both are read from the typer of E0.f, so that E6 uses exactly its conversions.
pub(crate) fn comparison_type(left: &LogicalType, right: &LogicalType) -> Option<LogicalType> {
    let text = if is_numeric(left) && is_numeric(right) {
        "LEFT_KEY - RIGHT_KEY"
    } else {
        "CASE WHEN TRUE THEN LEFT_KEY ELSE RIGHT_KEY END"
    };
    let expression = menura_expressions::parse(text).ok()?;
    let resolve = |reference: &Reference| -> Outcome<Typed> {
        match reference.name.text() {
            "LEFT_KEY" => Ok(Typed::value(left.clone(), true)),
            "RIGHT_KEY" => Ok(Typed::value(right.clone(), true)),
            _ => Err(Stop::ReportedElsewhere),
        }
    };
    let scope = TypingScope::new(&resolve, Aggregates::NotAllowed);
    let typed = type_expression(&expression, &scope).ok()?;
    typed.logical().cloned()
}

fn is_numeric(logical_type: &LogicalType) -> bool {
    matches!(
        logical_type,
        LogicalType::Integer { .. } | LogicalType::Decimal { .. } | LogicalType::Float { .. }
    )
}
