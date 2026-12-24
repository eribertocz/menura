//! The expected-failure list `conformance/ossie/expected-failures.yaml` (OSS-2.4).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::error::RunnerErrorKind;
use crate::ossie::roadmap::is_version;

/// Why a suite case does not pass yet, and when it is expected to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedFailure {
    /// Why the case does not pass, such as `not implemented`.
    pub reason: String,
    /// The roadmap version expected to make the case pass.
    pub fixed_in: String,
    /// The issue that will make the case pass, such as `#35`, once one exists.
    #[serde(default)]
    pub issue: Option<String>,
}

/// The expected-failure list, keyed by case (`<suite folder>/<case folder>`).
pub type ExpectedFailures = BTreeMap<String, ExpectedFailure>;

/// Parses the text of `expected-failures.yaml`.
///
/// # Errors
///
/// Returns [`RunnerErrorKind::Malformed`] when the text is not a mapping from case keys to
/// entries with `reason`, `fixed_in` and an optional `issue`, and nothing else.
pub fn parse_expected_failures(text: &str) -> Result<ExpectedFailures, RunnerErrorKind> {
    serde_saphyr::from_str(text).map_err(|error| RunnerErrorKind::Malformed(error.to_string()))
}

/// Checks that every entry of the list names a vendored case (OSS-2.4), so the list cannot keep
/// cases that no longer exist.
///
/// # Errors
///
/// Returns [`RunnerErrorKind::UnknownExpectedFailure`] for the first entry, in key order, that
/// names no case of `case_keys`.
pub fn check_entries(
    failures: &ExpectedFailures,
    case_keys: &BTreeSet<String>,
) -> Result<(), RunnerErrorKind> {
    match failures.keys().find(|key| !case_keys.contains(*key)) {
        Some(key) => Err(RunnerErrorKind::UnknownExpectedFailure(key.clone())),
        None => Ok(()),
    }
}

/// Checks that every entry's `fixed_in` is a `MAJOR.MINOR.PATCH` version with its own row in
/// `roadmap_versions`, the version rows of roadmap sections 7.1 and 7.2 (OSS-2.4).
///
/// # Errors
///
/// Returns, for the first entry in key order whose `fixed_in` breaks the rule,
/// [`RunnerErrorKind::FixedInNotAVersion`] when it is not `MAJOR.MINOR.PATCH`, such as `1.x`, and
/// [`RunnerErrorKind::FixedInWithoutRoadmapRow`] when no roadmap row has that version.
pub fn check_fixed_in(
    failures: &ExpectedFailures,
    roadmap_versions: &BTreeSet<String>,
) -> Result<(), RunnerErrorKind> {
    for (key, entry) in failures {
        if !is_version(&entry.fixed_in) {
            return Err(RunnerErrorKind::FixedInNotAVersion {
                case: key.clone(),
                fixed_in: entry.fixed_in.clone(),
            });
        }
        if !roadmap_versions.contains(&entry.fixed_in) {
            return Err(RunnerErrorKind::FixedInWithoutRoadmapRow {
                case: key.clone(),
                fixed_in: entry.fixed_in.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "wide_table/a01_shared_dimension:\n  reason: not implemented\n  \
                        fixed_in: \"0.7.0\"\n";

    #[test]
    fn sqj_10_2_join_without_measures_cases_of_natural_between_derived_tables_stay_listed() {
        let text = include_str!("../../../../conformance/ossie/expected-failures.yaml");
        let failures = parse_expected_failures(text).unwrap();
        for case in [
            "query/join_without_measures#5",
            "query/join_without_measures#6",
        ] {
            assert!(failures.contains_key(case), "{case} is not listed");
        }
    }

    #[test]
    fn oss_2_4_reads_the_reason_and_the_version_of_each_entry() {
        let failures = parse_expected_failures(LIST).unwrap();
        let entry = &failures["wide_table/a01_shared_dimension"];
        assert_eq!(entry.reason, "not implemented");
        assert_eq!(entry.fixed_in, "0.7.0");
        assert_eq!(entry.issue, None);
    }

    #[test]
    fn oss_2_4_reads_the_issue_of_an_entry_once_it_exists() {
        let text = format!("{LIST}  issue: \"#35\"\n");
        let failures = parse_expected_failures(&text).unwrap();
        assert_eq!(
            failures["wide_table/a01_shared_dimension"].issue.as_deref(),
            Some("#35")
        );
    }

    #[test]
    fn oss_2_4_rejects_an_entry_without_a_version() {
        let text = "wide_table/a01_shared_dimension:\n  reason: not implemented\n";
        assert!(matches!(
            parse_expected_failures(text),
            Err(RunnerErrorKind::Malformed(_))
        ));
    }

    #[test]
    fn oss_2_4_rejects_an_entry_that_names_no_vendored_case() {
        let failures = parse_expected_failures(LIST).unwrap();
        let cases = BTreeSet::from(["wide_table/a02_count_empty_input".to_owned()]);
        assert!(matches!(
            check_entries(&failures, &cases),
            Err(RunnerErrorKind::UnknownExpectedFailure(key)) if key == "wide_table/a01_shared_dimension"
        ));
    }

    #[test]
    fn oss_2_4_accepts_entries_that_name_vendored_cases() {
        let failures = parse_expected_failures(LIST).unwrap();
        let cases = BTreeSet::from(["wide_table/a01_shared_dimension".to_owned()]);
        assert!(check_entries(&failures, &cases).is_ok());
    }

    fn roadmap() -> BTreeSet<String> {
        BTreeSet::from(["0.7.0".to_owned(), "1.8.0".to_owned()])
    }

    fn list_fixed_in(fixed_in: &str) -> ExpectedFailures {
        let text = format!(
            "wide_table/a01_shared_dimension:\n  reason: not implemented\n  fixed_in: \"{fixed_in}\"\n"
        );
        parse_expected_failures(&text).unwrap()
    }

    #[test]
    fn oss_2_4_accepts_a_fixed_in_version_with_a_roadmap_row() {
        assert!(check_fixed_in(&list_fixed_in("1.8.0"), &roadmap()).is_ok());
    }

    #[test]
    fn oss_2_4_rejects_a_fixed_in_range() {
        assert!(matches!(
            check_fixed_in(&list_fixed_in("1.x"), &roadmap()),
            Err(RunnerErrorKind::FixedInNotAVersion { case, fixed_in })
                if case == "wide_table/a01_shared_dimension" && fixed_in == "1.x"
        ));
    }

    #[test]
    fn oss_2_4_rejects_a_fixed_in_that_is_not_major_minor_patch() {
        assert!(matches!(
            check_fixed_in(&list_fixed_in("1.8"), &roadmap()),
            Err(RunnerErrorKind::FixedInNotAVersion { .. })
        ));
    }

    #[test]
    fn oss_2_4_rejects_a_fixed_in_version_without_a_roadmap_row() {
        assert!(matches!(
            check_fixed_in(&list_fixed_in("1.9.9"), &roadmap()),
            Err(RunnerErrorKind::FixedInWithoutRoadmapRow { case, fixed_in })
                if case == "wide_table/a01_shared_dimension" && fixed_in == "1.9.9"
        ));
    }
}
