//! A run of the properties T6 and T7: the failure corpus first (T10), then the input sets
//! generated from a seed (T9).

use std::collections::BTreeMap;
use std::fmt;

use crate::properties::check::{
    Property, Violation, check_policy_nodes, check_security, compile_documents,
};
use crate::properties::generate;
use crate::properties::input::InputSet;
use crate::properties::render::render;

/// Where a failing input set comes from: a corpus entry, or a seed and an index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The corpus entry `conformance/properties/<property>/<entry>/` (T10).
    Entry(String),
    /// The input set `index` of `seed` (T9).
    Generated {
        /// The seed.
        seed: u64,
        /// The index of the input set.
        index: u64,
    },
}

/// One input set that fails one property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The property it fails.
    pub property: Property,
    /// Where it comes from.
    pub origin: Origin,
    /// Why it fails, without any value of the input set.
    pub violation: Violation,
}

/// What a run checked and found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    /// The failures, in the order found.
    pub findings: Vec<Finding>,
    /// How many input sets compiled with row policies to a plan.
    pub plans: usize,
    /// How many compilations with row policies stopped, by first error code.
    pub errors: BTreeMap<String, usize>,
}

/// Checks `properties` on `input`, adding every failure and the outcome to `summary`.
pub fn check_input_set(
    input: &InputSet,
    origin: &Origin,
    properties: &[Property],
    summary: &mut Summary,
) {
    let compiled = compile_documents(&render(input));
    match compiled.code() {
        None => summary.plans += 1,
        Some(code) => *summary.errors.entry(code.to_owned()).or_default() += 1,
    }
    for property in properties {
        let violation = match property {
            Property::Security => check_security(input),
            Property::PolicyNodes => check_policy_nodes(&compiled),
            Property::Determinism => None,
        };
        if let Some(violation) = violation {
            summary.findings.push(Finding {
                property: *property,
                origin: origin.clone(),
                violation,
            });
        }
    }
}

/// Checks `properties` on the `count` input sets of `seed`.
#[must_use]
pub fn run_generated(seed: u64, count: u64, properties: &[Property]) -> Summary {
    let mut summary = Summary::default();
    for index in 0..count {
        let input = generate(seed, index);
        check_input_set(
            &input,
            &Origin::Generated { seed, index },
            properties,
            &mut summary,
        );
    }
    summary
}

impl Summary {
    /// Adds the findings and outcomes of `other`.
    pub fn absorb(&mut self, other: Self) {
        self.findings.extend(other.findings);
        self.plans += other.plans;
        for (code, count) in other.errors {
            *self.errors.entry(code).or_default() += count;
        }
    }
}

impl fmt::Display for Finding {
    /// The property, the origin and the first error code, never the input (CI-7.4).
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let origin = match &self.origin {
            Origin::Entry(entry) => format!("corpus entry {entry}"),
            Origin::Generated { seed, index } => format!("seed {seed}, input set {index}"),
        };
        write!(
            formatter,
            "{} fails on {origin}: {}",
            self.property.rule(),
            self.violation
        )
    }
}
