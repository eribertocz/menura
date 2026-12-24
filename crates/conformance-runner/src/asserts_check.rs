//! The rules of CS-2.6e on the `asserts` member of a case, and the gate of CS-2.6h that makes
//! the member required.

use std::collections::BTreeSet;
use std::path::Path;

use crate::case::{Assertion, Case, EvidenceMember, RuleId};
use crate::error::{AssertsProblem, RunnerErrorKind};

/// The greatest number of characters of a `note` (CS-2.6e).
const NOTE_MAXIMUM_CHARACTERS: usize = 200;

/// The file whose existence makes `asserts` required on every case (CS-2.6h), from the
/// repository root.
const GATE_FILE: &str = "spec/review-only.txt";

/// Whether a case must have an `asserts` member (CS-2.6h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssertsRequirement {
    /// Before the gate: an `asserts` member is validated when the case has one.
    WhenPresent,
    /// From the gate: every case has an `asserts` member.
    Required,
}

impl AssertsRequirement {
    /// The requirement for the case file at `case_path`: [`Self::Required`] when a folder that
    /// contains the case holds `spec/review-only.txt` (CS-2.6h), [`Self::WhenPresent`] otherwise.
    #[must_use]
    pub fn for_case_file(case_path: &Path) -> Self {
        let gate_passed = case_path
            .ancestors()
            .skip(1)
            .any(|folder| folder.join(GATE_FILE).is_file());
        if gate_passed {
            Self::Required
        } else {
            Self::WhenPresent
        }
    }
}

/// Checks the `asserts` member of `case` as CS-2.6e states, and that it is present when
/// `requirement` is [`AssertsRequirement::Required`].
///
/// # Errors
///
/// [`RunnerErrorKind::Asserts`] naming the first problem found: a missing member, a key not in
/// `rules`, a rule of `rules` without a key, an empty `checks`, a checked member the case does
/// not have, or an empty or too long `note`.
pub(crate) fn check_asserts(
    case: &Case,
    requirement: AssertsRequirement,
) -> Result<(), RunnerErrorKind> {
    let Some(asserts) = &case.asserts else {
        return match requirement {
            AssertsRequirement::Required => Err(RunnerErrorKind::Asserts(AssertsProblem::Missing)),
            AssertsRequirement::WhenPresent => Ok(()),
        };
    };
    let cited: BTreeSet<&RuleId> = case.rules.iter().collect();
    if let Some(rule) = asserts.keys().find(|rule| !cited.contains(rule)) {
        return Err(problem(AssertsProblem::KeyNotInRules(rule.clone())));
    }
    if let Some(rule) = cited.iter().find(|rule| !asserts.contains_key(**rule)) {
        return Err(problem(AssertsProblem::RuleWithoutKey((*rule).clone())));
    }
    asserts
        .iter()
        .try_for_each(|(rule, assertion)| check_assertion(case, rule, assertion))
}

/// Checks the `checks` and `note` of the entry of one rule.
fn check_assertion(
    case: &Case,
    rule: &RuleId,
    assertion: &Assertion,
) -> Result<(), RunnerErrorKind> {
    if assertion.checks.is_empty() {
        return Err(problem(AssertsProblem::EmptyChecks(rule.clone())));
    }
    if let Some(member) = assertion
        .checks
        .iter()
        .find(|member| !has_member(case, **member))
    {
        return Err(problem(AssertsProblem::AbsentMember {
            rule: rule.clone(),
            member: member.name(),
        }));
    }
    if assertion.note.trim().is_empty() {
        return Err(problem(AssertsProblem::EmptyNote(rule.clone())));
    }
    if assertion.note.chars().count() > NOTE_MAXIMUM_CHARACTERS {
        return Err(problem(AssertsProblem::NoteTooLong(rule.clone())));
    }
    Ok(())
}

/// Whether `case` has `member`. `outcome` is always present; `warnings` is present when it lists
/// at least one code, since an empty list asserts nothing (CS-2.4b).
fn has_member(case: &Case, member: EvidenceMember) -> bool {
    let expect = &case.expect;
    match member {
        EvidenceMember::Outcome => true,
        EvidenceMember::Error => expect.error.is_some(),
        EvidenceMember::Alternatives => expect.alternatives.is_some(),
        EvidenceMember::Warnings => !expect.warnings.is_empty(),
        EvidenceMember::Location => expect.location.is_some(),
        EvidenceMember::Sql => expect.sql.is_some(),
        EvidenceMember::SqlClickhouse => expect.sql_clickhouse.is_some(),
        EvidenceMember::Clickhouse => expect.clickhouse.is_some(),
        EvidenceMember::Rows => expect.rows.is_some(),
        EvidenceMember::Lineage => expect.lineage.is_some(),
        EvidenceMember::DataVersions => expect.data_versions.is_some(),
        EvidenceMember::Explanation => expect.explanation.is_some(),
        EvidenceMember::Audit => expect.audit.is_some(),
        EvidenceMember::CacheKey => expect.cache_key.is_some(),
        EvidenceMember::Document => expect.document.is_some(),
        EvidenceMember::Oracle => case.oracle.is_some(),
    }
}

fn problem(problem: AssertsProblem) -> RunnerErrorKind {
    RunnerErrorKind::Asserts(problem)
}

#[cfg(test)]
mod tests;
