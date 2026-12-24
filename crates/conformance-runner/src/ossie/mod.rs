//! The vendored Apache Ossie suites of `conformance/ossie/` (CS-3): reads the cases of their
//! `ost` scripts, prepares and runs each one as CS-4.4 and CS-4.6 say, and checks the results
//! against the expected-failure list (OSS-2.4), which the Layer 3 suite blocks on (OSS-2.4b).
//! It also runs the portability ladder against its expected outcomes (OSS-2.7).

mod case_id;
mod catalog_schema;
mod comparison;
pub mod created_tables;
pub mod expected;
pub mod expected_failures;
pub mod expected_json;
mod json_comparison;
mod ost_text;
mod outer_order;
pub mod portability;
pub mod prepare;
mod query_run;
mod relation_models;
mod roadmap;
mod script_call;
pub mod script_cases;
mod script_text;
pub mod suite;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use menura_contracts::IncomingContract;
use serde_json::Value;

use crate::case::CaseId;
use crate::error::{RunnerError, RunnerErrorKind};
use crate::fixture::read_text;
use crate::report::{CaseResult, CaseStatus};
use expected_failures::{
    ExpectedFailure, ExpectedFailures, check_entries, check_fixed_in, parse_expected_failures,
};
use portability::{Ladder, read_ladder, run_ladder};
use prepare::prepare_case;
use query_run::query_mismatch;
use roadmap::roadmap_versions;
use suite::{OssieCase, Suite, discover_cases};

/// The area name that selects the Apache Ossie suites (`just conformance ossie`).
pub const OSSIE_AREA: &str = "ossie";

/// What running a case gave.
#[derive(Debug)]
enum CaseOutcome {
    /// The script of the case cannot be read (CS-4.4), with the reason; the case does not pass.
    Unreadable(String),
    /// A Layer 2 case has no model to compile with (CS-4.4, "Relations"), with the reason; the
    /// case does not pass.
    NoModel(String),
    /// The fixture or the model of the case cannot be prepared.
    Unprepared(RunnerError),
    /// The case ran and does not match its expectation, with the reason.
    Mismatch(String),
    /// The case ran and matches its expectation.
    Matched,
}

/// What the layout of `conformance/ossie/` holds once it is checked.
struct Suites {
    failures: ExpectedFailures,
    security_context: Value,
    cases: Vec<OssieCase>,
    ladder: Ladder,
}

/// Checks the layout of `ossie_directory` without running any suite case (CS-4.1): the
/// expected-failure list is well formed, every entry names a vendored case and has a `fixed_in`
/// version with its own row in `spec/07-roadmap.md` (OSS-2.4), and the runner security context
/// is valid (CS-4.5), and the expected outcomes of the portability ladder name every element
/// of its manifest and nothing else (OSS-2.7b).
///
/// # Errors
///
/// Returns a [`RunnerError`] when the suites or the roadmap cannot be read,
/// `expected-failures.yaml` is malformed, names a case that is not vendored or has a `fixed_in`
/// that is not a roadmap version, `runner-context.json` is not a valid security context, or
/// `portability-outcomes.yaml` is out of step with the ladder's manifest.
pub fn check_layout(ossie_directory: &Path) -> Result<(), RunnerError> {
    read_suites(ossie_directory).map(|_| ())
}

/// Runs every case of the suites vendored in `ossie_directory` (`just conformance ossie`,
/// OSS-2.3), after checking their layout as [`check_layout`] does.
///
/// Every case is run through `core` and compared with its expected result (CS-4.4, CS-4.6). A
/// case that does not pass, a case of a script that cannot be read included, is pending when it
/// is listed in `expected-failures.yaml` and fails when it is not; a case whose fixtures cannot be
/// prepared fails (OSS-2.4). A case of a suite that blocks fails when it passes while listed
/// (OSS-2.4b). Then every element of the portability ladder is run through `migrate` and
/// `describe` and compared with its expected outcome (OSS-2.7).
///
/// # Errors
///
/// Returns the errors of [`check_layout`], and a [`RunnerError`] when a fixture of the ladder
/// cannot be read.
pub fn run_suites(ossie_directory: &Path) -> Result<Vec<CaseResult>, RunnerError> {
    let suites = read_suites(ossie_directory)?;
    let mut results: Vec<CaseResult> = suites
        .cases
        .iter()
        .map(|case| {
            let outcome = run_case(case, &suites.security_context);
            CaseResult {
                id: CaseId::new(case.key()),
                rules: case.suite.rules(),
                status: case_status(case.suite, outcome, suites.failures.get(&case.key())),
            }
        })
        .collect();
    results.extend(run_ladder(
        &suites.ladder,
        ossie_directory,
        &suites.security_context,
    )?);
    Ok(results)
}

/// Reads and checks the layout of `ossie_directory`.
fn read_suites(ossie_directory: &Path) -> Result<Suites, RunnerError> {
    let failures_path = ossie_directory.join("expected-failures.yaml");
    let failures = parse_expected_failures(&read_text(&failures_path)?)
        .map_err(|kind| RunnerError::new(kind, &failures_path))?;
    let security_context = read_runner_context(&ossie_directory.join("runner-context.json"))?;
    let cases = discover_cases(ossie_directory)?;
    let keys: BTreeSet<String> = cases.iter().map(OssieCase::key).collect();
    check_entries(&failures, &keys).map_err(|kind| RunnerError::new(kind, &failures_path))?;
    let versions = roadmap_versions(&read_text(&roadmap_path(ossie_directory))?);
    check_fixed_in(&failures, &versions).map_err(|kind| RunnerError::new(kind, &failures_path))?;
    let ladder = read_ladder(ossie_directory)?;
    Ok(Suites {
        failures,
        security_context,
        cases,
        ladder,
    })
}

/// The roadmap of the repository whose suites are vendored in `ossie_directory`
/// (`conformance/ossie/`): `spec/07-roadmap.md`, which gives the versions `fixed_in` may name.
fn roadmap_path(ossie_directory: &Path) -> PathBuf {
    ossie_directory.join("../../spec/07-roadmap.md")
}

/// Prepares `case` and runs it.
fn run_case(case: &OssieCase, security_context: &Value) -> CaseOutcome {
    let script_case = match &case.reading.case {
        Ok(script_case) => script_case,
        Err(reason) => {
            return CaseOutcome::Unreadable(format!(
                "the script {} cannot be read (CS-4.4): {reason}",
                case.script_path().display()
            ));
        }
    };
    let model = match &script_case.model {
        Ok(model) => model,
        Err(reason) => {
            return CaseOutcome::NoModel(format!(
                "the case at line {} has no model to compile with (CS-4.4, Relations): {reason}",
                script_case.line
            ));
        }
    };
    match prepare_case(script_case, model, &case.suite_directory, security_context) {
        Err(error) => CaseOutcome::Unprepared(error),
        Ok((prepared, connection)) => match query_mismatch(&case.key(), &prepared, &connection) {
            Some(reason) => CaseOutcome::Mismatch(reason),
            None => CaseOutcome::Matched,
        },
    }
}

/// The status of a case of `suite` that gave `outcome`, listed with `entry` (OSS-2.4). A case
/// that passes while listed fails when its suite blocks (OSS-2.4b) and is pending otherwise.
fn case_status(suite: Suite, outcome: CaseOutcome, entry: Option<&ExpectedFailure>) -> CaseStatus {
    const NOT_LISTED: &str = "does not pass and is not listed in expected-failures.yaml (OSS-2.4)";
    const LISTED: &str =
        "passes while listed in expected-failures.yaml; remove its entry (OSS-2.4)";
    match (outcome, entry) {
        (CaseOutcome::Unprepared(error), _) => CaseStatus::Failed(error.to_string()),
        (CaseOutcome::Matched, None) => CaseStatus::Passed,
        (CaseOutcome::Matched, Some(_)) if suite.blocks() => CaseStatus::Failed(LISTED.to_owned()),
        (CaseOutcome::Matched, Some(_)) => CaseStatus::Pending(LISTED.to_owned()),
        (
            CaseOutcome::Mismatch(reason)
            | CaseOutcome::Unreadable(reason)
            | CaseOutcome::NoModel(reason),
            Some(entry),
        ) => CaseStatus::Pending(format!("{}: {reason}", listed_reason(entry))),
        (
            CaseOutcome::Mismatch(reason)
            | CaseOutcome::Unreadable(reason)
            | CaseOutcome::NoModel(reason),
            None,
        ) => CaseStatus::Failed(format!("{reason}; the case {NOT_LISTED}")),
    }
}

fn listed_reason(entry: &ExpectedFailure) -> String {
    format!(
        "{}, expected to pass in {} (OSS-2.4)",
        entry.reason, entry.fixed_in
    )
}

/// Reads `runner-context.json` and admits it as a security context (CS-4.5).
fn read_runner_context(path: &Path) -> Result<Value, RunnerError> {
    let contract = IncomingContract::SecurityContext;
    let invalid = |error: menura_contracts::AdmissionError| {
        RunnerError::new(
            RunnerErrorKind::InvalidRunnerContext(error.to_string()),
            path,
        )
    };
    let document = contract.parse_json(&read_text(path)?).map_err(invalid)?;
    contract.check_contract(&document).map_err(invalid)?;
    contract.validate(&document).map_err(invalid)?;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> ExpectedFailure {
        ExpectedFailure {
            reason: "not implemented".to_owned(),
            fixed_in: "0.7.0".to_owned(),
            issue: None,
        }
    }

    fn mismatch() -> CaseOutcome {
        CaseOutcome::Mismatch("no".to_owned())
    }

    #[test]
    fn oss_2_4_a_listed_case_that_does_not_pass_is_pending_with_its_reason() {
        for suite in Suite::ALL {
            assert_eq!(
                case_status(suite, mismatch(), Some(&entry())),
                CaseStatus::Pending(
                    "not implemented, expected to pass in 0.7.0 (OSS-2.4): no".to_owned()
                )
            );
        }
    }

    #[test]
    fn oss_2_4_a_case_that_does_not_pass_and_is_not_listed_fails() {
        for suite in Suite::ALL {
            assert!(matches!(
                case_status(suite, mismatch(), None),
                CaseStatus::Failed(_)
            ));
        }
    }

    #[test]
    fn oss_2_5_a_case_in_the_expected_failure_list_is_never_reported_as_passed() {
        let outcomes = || {
            [
                CaseOutcome::Matched,
                mismatch(),
                CaseOutcome::Unreadable("no".to_owned()),
                CaseOutcome::NoModel("no".to_owned()),
            ]
        };
        for suite in Suite::ALL {
            for outcome in outcomes() {
                assert_ne!(
                    case_status(suite, outcome, Some(&entry())),
                    CaseStatus::Passed
                );
            }
        }
    }

    #[test]
    fn cs_4_6_a_case_that_matches_and_is_not_listed_passes() {
        for suite in Suite::ALL {
            assert_eq!(
                case_status(suite, CaseOutcome::Matched, None),
                CaseStatus::Passed
            );
        }
    }

    #[test]
    fn oss_2_4b_a_layer_3_case_that_passes_while_listed_fails_the_build() {
        assert!(matches!(
            case_status(Suite::WideTable, CaseOutcome::Matched, Some(&entry())),
            CaseStatus::Failed(_)
        ));
    }

    #[test]
    fn oss_2_4_a_layer_2_case_that_passes_while_listed_is_pending_while_layer_2_does_not_block() {
        assert!(matches!(
            case_status(Suite::Query, CaseOutcome::Matched, Some(&entry())),
            CaseStatus::Pending(_)
        ));
    }

    #[test]
    fn cs_4_4_a_case_of_a_script_that_cannot_be_read_does_not_pass() {
        for suite in Suite::ALL {
            let unreadable = || CaseOutcome::Unreadable("no".to_owned());
            assert!(matches!(
                case_status(suite, unreadable(), Some(&entry())),
                CaseStatus::Pending(_)
            ));
            assert!(matches!(
                case_status(suite, unreadable(), None),
                CaseStatus::Failed(_)
            ));
        }
    }

    #[test]
    fn cs_4_4_a_layer_2_case_without_the_model_its_relations_name_does_not_pass() {
        let no_model = || CaseOutcome::NoModel("no".to_owned());
        assert!(matches!(
            case_status(Suite::Query, no_model(), Some(&entry())),
            CaseStatus::Pending(_)
        ));
        assert!(matches!(
            case_status(Suite::Query, no_model(), None),
            CaseStatus::Failed(_)
        ));
    }

    #[test]
    fn cs_4_4_a_case_whose_fixture_cannot_be_prepared_fails() {
        for suite in Suite::ALL {
            let error = RunnerError::new(RunnerErrorKind::NoRules, "x");
            assert!(matches!(
                case_status(suite, CaseOutcome::Unprepared(error), Some(&entry())),
                CaseStatus::Failed(_)
            ));
        }
    }
}
