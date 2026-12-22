//! Row policies of the generated datasets, and the attributes their conditions name.

use crate::properties::generate::values::value;
use crate::properties::input::{Attribute, Condition, Dataset, Field, Operator, Policy};
use crate::properties::random::Random;

const OPERATORS: [Operator; 4] = [
    Operator::Equal,
    Operator::NotEqual,
    Operator::Less,
    Operator::GreaterOrEqual,
];

/// Gives every other dataset 1 or 2 row policies, and returns the attributes their conditions
/// name, `a1`, `a2`, …, in order of first use.
pub(super) fn add_policies(
    random: &mut Random,
    datasets: &mut [Dataset],
    roles: &[String],
) -> Vec<Attribute> {
    let mut attributes = Vec::new();
    for dataset in datasets.iter_mut() {
        if random.chance(1, 2) {
            continue;
        }
        for number in 1..=random.between(1, 2) {
            let fields: Vec<&Field> = dataset
                .fields
                .iter()
                .filter(|field| !field.name.starts_with('k'))
                .collect();
            let Some(field) = random.pick(&fields).copied().cloned() else {
                continue;
            };
            let condition = condition(random, &field, &mut attributes);
            let scoped = if random.chance(1, 2) {
                random.subset(roles)
            } else {
                Vec::new()
            };
            let exempt_roles = if random.chance(1, 3) {
                random.subset(roles)
            } else {
                Vec::new()
            };
            dataset.policies.push(Policy {
                name: format!("{}_p{number}", dataset.name),
                condition,
                roles: scoped,
                exempt_roles,
            });
        }
    }
    attributes
}

/// A condition on `field`: a comparison with a literal, with a new scalar attribute, or a
/// `[NOT] IN` test against a new list attribute, each one time in three.
fn condition(random: &mut Random, field: &Field, attributes: &mut Vec<Attribute>) -> Condition {
    let operator = OPERATORS[random.below(OPERATORS.len())];
    match random.below(3) {
        0 => Condition::Literal {
            field: field.name.clone(),
            operator,
            literal: value(random, field.kind),
        },
        choice => {
            let list = choice == 2;
            let name = format!("a{}", attributes.len() + 1);
            attributes.push(Attribute {
                name: name.clone(),
                kind: field.kind,
                list,
            });
            if list {
                Condition::InList {
                    field: field.name.clone(),
                    attribute: name,
                    negated: random.chance(1, 2),
                }
            } else {
                Condition::Attribute {
                    field: field.name.clone(),
                    operator,
                    attribute: name,
                }
            }
        }
    }
}
