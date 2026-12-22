//! The expected outcomes of the portability ladder, `portability-outcomes.yaml` (OSS-2.7b), and
//! the checks that keep the list in step with the manifest.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;

use super::manifest::Variant;
use crate::error::RunnerErrorKind;

/// The outcome an element gets through one function (OSS-2.7a), from the vocabulary of the
/// manifest. The other outcomes of the vocabulary describe a converter's output and never occur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Outcome {
    /// The element survives unchanged.
    Portable,
    /// `describe` omits the element and `validate` reports a warning at it or inside it.
    DroppedDiagnosed,
    /// `describe` omits the element without such a warning.
    DroppedSilent,
    /// The load fails.
    Rejected,
}

impl Outcome {
    /// Whether the outcome may be listed as expected: `DROPPED_SILENT` and `REJECTED` never are
    /// (OSS-2.7b).
    #[must_use]
    pub fn is_accepted(self) -> bool {
        matches!(self, Self::Portable | Self::DroppedDiagnosed)
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Portable => "PORTABLE",
            Self::DroppedDiagnosed => "DROPPED_DIAGNOSED",
            Self::DroppedSilent => "DROPPED_SILENT",
            Self::Rejected => "REJECTED",
        })
    }
}

/// The expected outcomes of one element.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedOutcomes {
    /// Through `migrate`.
    pub migrate: Outcome,
    /// Through `describe`.
    pub describe: Outcome,
    /// The rule or deviation that causes an outcome other than `PORTABLE`; present exactly when
    /// one of the two outcomes is not `PORTABLE`.
    #[serde(default)]
    pub reason: Option<String>,
}

/// The expected outcomes, by variant id, then by element name.
pub type PortabilityOutcomes = BTreeMap<String, BTreeMap<String, ExpectedOutcomes>>;

/// Parses the text of `portability-outcomes.yaml`.
///
/// # Errors
///
/// Returns [`RunnerErrorKind::Malformed`] when the text is not a mapping from variant ids to
/// mappings from element names to entries with `migrate`, `describe` and an optional `reason`.
pub fn parse_outcomes(text: &str) -> Result<PortabilityOutcomes, RunnerErrorKind> {
    serde_saphyr::from_str(text).map_err(|error| RunnerErrorKind::Malformed(error.to_string()))
}

/// Checks the list against the manifest's `variants` (OSS-2.7b): every element of every variant
/// is listed, every entry names an element of the manifest, no entry expects `DROPPED_SILENT`
/// or `REJECTED`, and an entry has a `reason` exactly when one of its outcomes is not
/// `PORTABLE`.
///
/// # Errors
///
/// Returns [`RunnerErrorKind::PortabilityOutcomes`] naming the first problem.
pub fn check_outcomes(
    outcomes: &PortabilityOutcomes,
    variants: &[Variant],
) -> Result<(), RunnerErrorKind> {
    let problem = |text: String| Err(RunnerErrorKind::PortabilityOutcomes(text));
    let mut known = BTreeSet::new();
    for variant in variants {
        for element in &variant.elements {
            known.insert((variant.id.as_str(), element.name.as_str()));
            if outcomes
                .get(&variant.id)
                .and_then(|elements| elements.get(&element.name))
                .is_none()
            {
                return problem(format!(
                    "`{}` of `{}` is not listed",
                    element.name, variant.id
                ));
            }
        }
    }
    for (variant, elements) in outcomes {
        for (element, expected) in elements {
            if !known.contains(&(variant.as_str(), element.as_str())) {
                return problem(format!(
                    "the entry `{element}` of `{variant}` names no element of the manifest"
                ));
            }
            if let Some(text) = entry_problem(expected) {
                return problem(format!("the entry `{element}` of `{variant}` {text}"));
            }
        }
    }
    Ok(())
}

/// What is wrong with one entry, if anything.
fn entry_problem(expected: &ExpectedOutcomes) -> Option<String> {
    for outcome in [expected.migrate, expected.describe] {
        if !outcome.is_accepted() {
            return Some(format!(
                "expects {outcome}, which is a defect to fix, never an expected outcome"
            ));
        }
    }
    let all_portable =
        expected.migrate == Outcome::Portable && expected.describe == Outcome::Portable;
    match (&expected.reason, all_portable) {
        (None, false) => Some("has an outcome other than PORTABLE and no `reason`".to_owned()),
        (Some(_), true) => Some("is PORTABLE through both functions and has a `reason`".to_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ossie::portability::manifest::{Element, ElementKind};

    fn variants() -> Vec<Variant> {
        vec![Variant {
            id: "M0.q".to_owned(),
            file: "m0/q.ossie.yaml".to_owned(),
            elements: vec![Element {
                kind: ElementKind::Metric,
                name: "total_amount".to_owned(),
                metrics_in: None,
            }],
        }]
    }

    fn checked(text: &str) -> Result<(), RunnerErrorKind> {
        check_outcomes(&parse_outcomes(text).unwrap(), &variants())
    }

    #[test]
    fn oss_2_7b_a_complete_list_passes() {
        let text = "M0.q:\n  total_amount: {migrate: PORTABLE, describe: PORTABLE}\n";
        assert!(checked(text).is_ok());
    }

    #[test]
    fn oss_2_7b_a_stale_entry_fails() {
        let text = "M0.q:\n  total_amount: {migrate: PORTABLE, describe: PORTABLE}\n  gone: {migrate: PORTABLE, describe: PORTABLE}\n";
        assert!(matches!(
            checked(text),
            Err(RunnerErrorKind::PortabilityOutcomes(_))
        ));
        let text = "M0.q:\n  total_amount: {migrate: PORTABLE, describe: PORTABLE}\nM9.x:\n  total_amount: {migrate: PORTABLE, describe: PORTABLE}\n";
        assert!(matches!(
            checked(text),
            Err(RunnerErrorKind::PortabilityOutcomes(_))
        ));
    }

    #[test]
    fn oss_2_7b_a_missing_element_fails() {
        assert!(matches!(
            checked("{}\n"),
            Err(RunnerErrorKind::PortabilityOutcomes(_))
        ));
    }

    #[test]
    fn oss_2_7b_a_dropped_silent_or_rejected_entry_fails() {
        for outcome in ["DROPPED_SILENT", "REJECTED"] {
            let text = format!(
                "M0.q:\n  total_amount: {{migrate: PORTABLE, describe: {outcome}, reason: x}}\n"
            );
            assert!(matches!(
                checked(&text),
                Err(RunnerErrorKind::PortabilityOutcomes(_))
            ));
        }
    }

    #[test]
    fn oss_2_7b_a_reason_is_given_exactly_for_an_outcome_other_than_portable() {
        let without = "M0.q:\n  total_amount: {migrate: PORTABLE, describe: DROPPED_DIAGNOSED}\n";
        assert!(checked(without).is_err());
        let needless =
            "M0.q:\n  total_amount: {migrate: PORTABLE, describe: PORTABLE, reason: x}\n";
        assert!(checked(needless).is_err());
        let given = "M0.q:\n  total_amount: {migrate: PORTABLE, describe: DROPPED_DIAGNOSED, reason: W0F-01}\n";
        assert!(checked(given).is_ok());
    }
}
