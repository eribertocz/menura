//! The row filter `G AND R` of a dataset for a user (E4-6.2 to E4-6.4).

use crate::properties::input::{Dataset, Policy, SecurityContext, Value};
use crate::properties::reference::truth::{Truth, evaluate};

/// Whether row `row` of `dataset` passes the dataset's own row filter `G AND R` for the user
/// of `context` (E4-6.2): (1) every policy the user is exempt from is dropped; (2) `R` is the
/// AND of the remaining policies without `roles`; (3) `G` is TRUE when no remaining policy has
/// `roles` (E4-6.2, E4-6.3), and otherwise the OR of the remaining role-scoped policies that
/// list one of the user's roles, FALSE when none does (E4-6.4). The row passes only when the
/// filter is TRUE.
#[must_use]
pub fn row_passes(dataset: &Dataset, row: &[Value], context: &SecurityContext) -> bool {
    let holds = |roles: &[String]| roles.iter().any(|role| context.roles.contains(role));
    let remaining: Vec<&Policy> = dataset
        .policies
        .iter()
        .filter(|policy| !holds(&policy.exempt_roles))
        .collect();
    let truth = |policy: &Policy| {
        evaluate(
            &policy.condition,
            |field| dataset.field_index(field).and_then(|index| row.get(index)),
            |attribute| context.attribute(attribute),
        )
    };
    let unscoped = remaining
        .iter()
        .filter(|policy| policy.roles.is_empty())
        .fold(Truth::True, |filter, policy| filter.and(truth(policy)));
    let scoped: Vec<&&Policy> = remaining
        .iter()
        .filter(|policy| !policy.roles.is_empty())
        .collect();
    let granted = if scoped.is_empty() {
        Truth::True
    } else {
        scoped
            .iter()
            .filter(|policy| holds(&policy.roles))
            .fold(Truth::False, |filter, policy| filter.or(truth(policy)))
    };
    granted.and(unscoped) == Truth::True
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::input::{AttributeValue, Condition, Field, FieldKind, Operator};

    fn policy(name: &str, literal: i64, roles: &[&str], exempt: &[&str]) -> Policy {
        Policy {
            name: name.to_owned(),
            condition: Condition::Literal {
                field: "f".to_owned(),
                operator: Operator::Equal,
                literal: Value::Integer(literal),
            },
            roles: roles.iter().map(|role| (*role).to_owned()).collect(),
            exempt_roles: exempt.iter().map(|role| (*role).to_owned()).collect(),
        }
    }

    fn dataset(policies: Vec<Policy>) -> Dataset {
        Dataset {
            name: "d".to_owned(),
            fields: vec![
                Field {
                    name: "id".to_owned(),
                    kind: FieldKind::Integer,
                    nullable: false,
                },
                Field {
                    name: "f".to_owned(),
                    kind: FieldKind::Integer,
                    nullable: true,
                },
            ],
            rows: Vec::new(),
            policies,
        }
    }

    fn context(roles: &[&str]) -> SecurityContext {
        SecurityContext {
            roles: roles.iter().map(|role| (*role).to_owned()).collect(),
            attributes: Vec::new(),
        }
    }

    fn row(value: Value) -> Vec<Value> {
        vec![Value::Integer(1), value]
    }

    #[test]
    fn e4_6_2_unscoped_policies_are_anded_and_scoped_ones_ored() {
        let data = dataset(vec![
            policy("a", 1, &["r"], &[]),
            policy("b", 2, &["r"], &[]),
            policy("c", 2, &[], &[]),
        ]);
        let user = context(&["r"]);
        assert!(row_passes(&data, &row(Value::Integer(2)), &user));
        assert!(!row_passes(&data, &row(Value::Integer(1)), &user));
    }

    #[test]
    fn e4_6_3_exemption_from_every_scoped_policy_makes_g_true() {
        let data = dataset(vec![policy("a", 1, &["r"], &["boss"])]);
        assert!(row_passes(
            &data,
            &row(Value::Integer(5)),
            &context(&["boss"])
        ));
        let unscoped = dataset(vec![policy("a", 1, &[], &["boss"])]);
        assert!(row_passes(
            &unscoped,
            &row(Value::Integer(5)),
            &context(&["boss"])
        ));
        assert!(!row_passes(
            &unscoped,
            &row(Value::Integer(5)),
            &context(&["r"])
        ));
    }

    #[test]
    fn e4_6_4_no_grant_hides_every_row() {
        let data = dataset(vec![policy("a", 1, &["r"], &[])]);
        assert!(!row_passes(
            &data,
            &row(Value::Integer(1)),
            &context(&["other"])
        ));
        assert!(!row_passes(&data, &row(Value::Integer(1)), &context(&[])));
    }

    #[test]
    fn a_null_condition_hides_the_row() {
        let data = dataset(vec![policy("a", 1, &[], &[])]);
        assert!(!row_passes(&data, &row(Value::Null), &context(&[])));
        assert!(row_passes(
            &dataset(Vec::new()),
            &row(Value::Null),
            &context(&[])
        ));
    }

    #[test]
    fn e4_6_9a_empty_list_attribute() {
        let mut data = dataset(Vec::new());
        for (name, negated) in [("in", false), ("not_in", true)] {
            data.policies = vec![Policy {
                name: name.to_owned(),
                condition: Condition::InList {
                    field: "f".to_owned(),
                    attribute: "a".to_owned(),
                    negated,
                },
                roles: Vec::new(),
                exempt_roles: Vec::new(),
            }];
            let mut user = context(&[]);
            user.attributes = vec![("a".to_owned(), AttributeValue::List(Vec::new()))];
            assert_eq!(row_passes(&data, &row(Value::Null), &user), negated);
            assert_eq!(row_passes(&data, &row(Value::Integer(3)), &user), negated);
        }
    }
}
