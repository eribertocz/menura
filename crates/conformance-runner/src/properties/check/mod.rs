//! The property checks of T6 and T7 and the differential test of CS-4.7 over one input set,
//! through the public functions of `core`, executing on `DuckDB` with the settings of CS-4.2.

mod compilation;
mod differential;
mod policy_nodes;
mod security;
#[cfg(test)]
mod substitution;

pub use compilation::{Compiled, compile_documents, compile_documents_for};
pub use differential::{ClickhouseTarget, DialectViolation, Differential, check_differential};
pub use policy_nodes::check_policy_nodes;
pub use security::check_security;

use std::fmt;

pub use crate::properties::property::Property;

/// Why an input set fails a property. It names the first error code or `abort`, never a value
/// of the input set, so that it can be printed by the scheduled run (CI-7.4, THR-5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The first error code involved, `abort`, or `rows` when the result rows differ.
    pub code: String,
    /// What failed, without any value of the input set.
    pub reason: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::generate;

    #[test]
    fn t6_t7_the_first_input_sets_of_seed_1_hold_both_properties() {
        let mut plans = 0;
        for index in 0..16 {
            let input = generate(1, index);
            assert_eq!(check_security(&input), None, "input set {index}");
            let compiled = compile_documents(&crate::properties::render(&input));
            assert_eq!(check_policy_nodes(&compiled), None, "input set {index}");
            plans += usize::from(compiled.code().is_none());
        }
        assert!(plans >= 8, "{plans} plans");
    }

    #[test]
    fn t4_every_property_has_its_rule_and_corpus_folder() {
        for property in Property::ALL {
            assert_eq!(Property::parse(property.folder()), Some(property));
            assert_eq!(Property::parse(property.rule()), Some(property));
        }
    }
}
