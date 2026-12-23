//! Three-valued logic of SQL, for the reference evaluation of row policy conditions.

use std::cmp::Ordering;

use crate::properties::input::{AttributeValue, Condition, Operator, Value};

/// A truth value of SQL: a NULL operand makes a comparison `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Truth {
    /// TRUE.
    True,
    /// FALSE.
    False,
    /// NULL.
    Unknown,
}

impl Truth {
    /// `self AND other`.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::True, Self::True) => Self::True,
            _ => Self::Unknown,
        }
    }

    /// `self OR other`.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::True, _) | (_, Self::True) => Self::True,
            (Self::False, Self::False) => Self::False,
            _ => Self::Unknown,
        }
    }

    fn of(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }
}

/// `left <operator> right`, `Unknown` when either is NULL.
#[must_use]
pub fn compare(left: &Value, operator: Operator, right: &Value) -> Truth {
    if *left == Value::Null || *right == Value::Null {
        return Truth::Unknown;
    }
    let ordering = left.cmp(right);
    Truth::of(match operator {
        Operator::Equal => ordering == Ordering::Equal,
        Operator::NotEqual => ordering != Ordering::Equal,
        Operator::Less => ordering == Ordering::Less,
        Operator::GreaterOrEqual => ordering != Ordering::Less,
    })
}

/// `value [NOT] IN (items)`: over an empty list, `IN` is FALSE and `NOT IN` is TRUE whatever
/// `value` is, NULL included (E4-6.9a).
#[must_use]
pub fn in_list(value: &Value, items: &[Value], negated: bool) -> Truth {
    if items.is_empty() {
        return Truth::of(negated);
    }
    if *value == Value::Null {
        return Truth::Unknown;
    }
    let found = items.iter().any(|item| item == value);
    Truth::of(found != negated)
}

/// The truth of `condition` for a row, read through `field_value`, with the attribute values
/// read through `attribute`. An attribute of the wrong shape is `Unknown`, which the generator
/// never produces.
pub fn evaluate<'row>(
    condition: &Condition,
    field_value: impl Fn(&str) -> Option<&'row Value>,
    attribute: impl Fn(&str) -> Option<&'row AttributeValue>,
) -> Truth {
    match condition {
        Condition::Literal {
            field,
            operator,
            literal,
        } => field_value(field).map_or(Truth::Unknown, |value| compare(value, *operator, literal)),
        Condition::Attribute {
            field,
            operator,
            attribute: name,
        } => match (field_value(field), attribute(name)) {
            (Some(value), Some(AttributeValue::Scalar(scalar))) => {
                compare(value, *operator, scalar)
            }
            _ => Truth::Unknown,
        },
        Condition::InList {
            field,
            attribute: name,
            negated,
        } => match (field_value(field), attribute(name)) {
            (Some(value), Some(AttributeValue::List(items))) => in_list(value, items, *negated),
            _ => Truth::Unknown,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e4_6_9a_empty_list_is_false_for_in_and_true_for_not_in_even_for_null() {
        assert_eq!(in_list(&Value::Null, &[], false), Truth::False);
        assert_eq!(in_list(&Value::Null, &[], true), Truth::True);
        assert_eq!(in_list(&Value::Integer(1), &[], false), Truth::False);
        assert_eq!(in_list(&Value::Integer(1), &[], true), Truth::True);
    }

    #[test]
    fn null_compares_unknown() {
        let one = Value::Integer(1);
        assert_eq!(compare(&Value::Null, Operator::Equal, &one), Truth::Unknown);
        assert_eq!(
            in_list(&Value::Null, std::slice::from_ref(&one), true),
            Truth::Unknown
        );
        assert_eq!(compare(&one, Operator::GreaterOrEqual, &one), Truth::True);
        assert_eq!(compare(&one, Operator::Less, &one), Truth::False);
    }

    #[test]
    fn three_valued_and_or() {
        assert_eq!(Truth::Unknown.and(Truth::False), Truth::False);
        assert_eq!(Truth::Unknown.and(Truth::True), Truth::Unknown);
        assert_eq!(Truth::Unknown.or(Truth::True), Truth::True);
        assert_eq!(Truth::Unknown.or(Truth::False), Truth::Unknown);
    }
}
