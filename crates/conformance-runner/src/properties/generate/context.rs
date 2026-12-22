//! The security context of a generated input set.

use crate::properties::generate::values::value;
use crate::properties::input::{Attribute, AttributeValue, SecurityContext};
use crate::properties::random::Random;

/// A context with any subset of `roles` (an empty subset, which sees nothing, is redrawn as
/// one role three times in four, so that most input sets reach the stages after E2), and a value for every attribute: a scalar, or a list
/// of 0 to 3 values, empty one time in three.
pub(super) fn security_context(
    random: &mut Random,
    roles: &[String],
    attributes: &[Attribute],
) -> SecurityContext {
    let mut chosen = random.subset(roles);
    if chosen.is_empty() && random.chance(3, 4) {
        chosen.extend(random.pick(roles).cloned());
    }
    let attributes = attributes
        .iter()
        .map(|attribute| {
            let value = if attribute.list {
                let count = if random.chance(1, 3) {
                    0
                } else {
                    random.between(1, 3)
                };
                AttributeValue::List((0..count).map(|_| value(random, attribute.kind)).collect())
            } else {
                AttributeValue::Scalar(value(random, attribute.kind))
            };
            (attribute.name.clone(), value)
        })
        .collect();
    SecurityContext {
        roles: chosen,
        attributes,
    }
}
