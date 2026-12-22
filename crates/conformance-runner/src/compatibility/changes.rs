//! `conformance/compat/changes.yaml` (CS-6.4): the replayed cases whose outcome a release
//! changed on purpose, with the release and the rule each now follows.

use std::fs;
use std::path::Path;

use menura_contracts::ContractVersion;
use serde::Deserialize;

use crate::error::{RunnerError, RunnerErrorKind};

/// One intended change: `case` gives another outcome from `release` on, by `rule`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IntendedChange {
    /// The conformance case whose outcome changed.
    pub case: String,
    /// The release that changed it.
    pub release: String,
    /// The rule it now follows.
    pub rule: String,
}

/// The intended changes of the compatibility suite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IntendedChanges {
    changes: Vec<(IntendedChange, ContractVersion)>,
}

impl IntendedChanges {
    /// Reads the file at `path`, a YAML list, empty when nothing changed.
    pub(crate) fn read(path: &Path) -> Result<Self, RunnerError> {
        let text = fs::read_to_string(path)
            .map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), path))?;
        Self::parse(&text)
            .map_err(|message| RunnerError::new(RunnerErrorKind::MalformedChanges(message), path))
    }

    /// Reads the text of the file.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let entries: Vec<IntendedChange> =
            serde_saphyr::from_str(text).map_err(|error| error.to_string())?;
        let mut changes = Vec::with_capacity(entries.len());
        for entry in entries {
            let release = ContractVersion::parse(&entry.release).ok_or_else(|| {
                format!(
                    "release `{}` of `{}` is not a version",
                    entry.release, entry.case
                )
            })?;
            if entry.rule.trim().is_empty() {
                return Err(format!("the change of `{}` names no rule", entry.case));
            }
            changes.push((entry, release));
        }
        Ok(Self { changes })
    }

    /// The change that explains a new outcome of `case` since the release `captured`: one
    /// made by a later release.
    pub(crate) fn explaining(
        &self,
        case: &str,
        captured: ContractVersion,
    ) -> Option<&IntendedChange> {
        self.changes
            .iter()
            .find(|(change, release)| change.case == case && *release > captured)
            .map(|(change, _)| change)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> ContractVersion {
        ContractVersion::parse(text).unwrap()
    }

    #[test]
    fn cs_6_4_an_empty_list_explains_nothing() {
        let changes = IntendedChanges::parse("[]\n").unwrap();
        assert_eq!(
            changes.explaining("e2-ambiguous-001", version("1.6.2")),
            None
        );
    }

    #[test]
    fn cs_6_4_a_change_of_a_later_release_explains_the_case() {
        let text = "- {case: e2-ambiguous-001, release: \"1.7.0\", rule: E2-5.2}\n";
        let changes = IntendedChanges::parse(text).unwrap();
        let change = changes
            .explaining("e2-ambiguous-001", version("1.6.2"))
            .unwrap();
        assert_eq!(change.rule, "E2-5.2");
        assert_eq!(
            changes.explaining("e2-ambiguous-001", version("1.7.0")),
            None
        );
        assert_eq!(changes.explaining("other-001", version("1.6.2")), None);
    }

    #[test]
    fn cs_6_4_an_entry_needs_a_version_and_a_rule() {
        assert!(IntendedChanges::parse("- {case: a, release: next, rule: X-1}\n").is_err());
        assert!(IntendedChanges::parse("- {case: a, release: \"1.7.0\", rule: \" \"}\n").is_err());
        assert!(IntendedChanges::parse("- {case: a, release: \"1.7.0\"}\n").is_err());
    }
}
