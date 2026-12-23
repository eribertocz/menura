//! The rules of CS-2.3a, CS-2.11 to CS-2.15, CS-2.17 and CS-2.18 on which outcomes allow which
//! output expectations and compile options.

use crate::case::{Case, ClickhouseExpectation, Outcome};
use crate::error::RunnerErrorKind;

/// Checks that every output expectation of `case` is allowed with its outcome, and that a
/// `describe` or `integrity_checks` case names its golden `document` (CS-2.3a, CS-2.11 to
/// CS-2.15, CS-2.17, CS-2.18).
///
/// # Errors
///
/// [`RunnerErrorKind::ExpectationNotAllowed`] naming the first member the outcome does not
/// allow, or [`RunnerErrorKind::MissingDocument`].
pub(crate) fn check_output_expectations(case: &Case) -> Result<(), RunnerErrorKind> {
    let outcome = case.expect.outcome;
    if outcome != Outcome::Error {
        refuse_present(&[(
            "alternatives",
            "CS-2.17",
            case.expect.alternatives.is_some(),
        )])?;
    }
    if !matches!(outcome, Outcome::Plan | Outcome::Error) {
        refuse_present(&[("compile_options", "CS-2.18", case.compile_options.is_some())])?;
    }
    check_clickhouse_expectations(case)?;
    if outcome != Outcome::Plan {
        refuse_present(&[(
            "data_versions",
            "CS-2.11",
            case.expect.data_versions.is_some(),
        )])?;
    }
    if outcome.returns_document() {
        return check_document_case(case);
    }
    let expect = &case.expect;
    let plan_only = [
        ("lineage", "CS-2.11", expect.lineage.is_some()),
        ("explanation", "CS-2.12", expect.explanation.is_some()),
        ("cache_key", "CS-2.14", expect.cache_key.is_some()),
    ];
    if outcome != Outcome::Plan {
        refuse_present(&plan_only)?;
    }
    if !matches!(outcome, Outcome::Plan | Outcome::Error) {
        refuse_present(&[("audit", "CS-2.13", expect.audit.is_some())])?;
    }
    refuse_present(&[("document", "CS-2.15", expect.document.is_some())])
}

/// `sql_clickhouse` and `clickhouse` belong to the cases that run on `ClickHouse`, `plan` and
/// `runtime_error`, and a case sets `clickhouse` instead of `sql_clickhouse`, never both;
/// `clickhouse_location` goes only with `clickhouse: e_unsupported_query` (CS-2.3a).
fn check_clickhouse_expectations(case: &Case) -> Result<(), RunnerErrorKind> {
    let expect = &case.expect;
    let members = [
        ("sql_clickhouse", "CS-2.3a", expect.sql_clickhouse.is_some()),
        ("clickhouse", "CS-2.3a", expect.clickhouse.is_some()),
        (
            "clickhouse_location",
            "CS-2.3a",
            expect.clickhouse_location.is_some(),
        ),
    ];
    if !matches!(expect.outcome, Outcome::Plan | Outcome::RuntimeError) {
        refuse_present(&members)?;
    }
    if expect.sql_clickhouse.is_some() {
        refuse_present(&members[1..])?;
    }
    if expect.clickhouse != Some(ClickhouseExpectation::UnsupportedQuery) {
        refuse_present(&members[2..])?;
    }
    Ok(())
}

/// A `describe` or `integrity_checks` case requires `document` and forbids the members of
/// query outcomes (CS-2.15).
fn check_document_case(case: &Case) -> Result<(), RunnerErrorKind> {
    let expect = &case.expect;
    let forbidden = [
        ("query", case.query.is_some()),
        ("error", expect.error.is_some()),
        ("location", expect.location.is_some()),
        ("sql", expect.sql.is_some()),
        ("rows", expect.rows.is_some()),
        ("row_order", expect.row_order.is_some()),
        ("tolerance", expect.tolerance.is_some()),
        ("lineage", expect.lineage.is_some()),
        ("explanation", expect.explanation.is_some()),
        ("audit", expect.audit.is_some()),
        ("cache_key", expect.cache_key.is_some()),
    ];
    let forbidden = forbidden.map(|(member, present)| (member, "CS-2.15", present));
    refuse_present(&forbidden)?;
    if expect.document.is_none() {
        return Err(RunnerErrorKind::MissingDocument);
    }
    Ok(())
}

/// Fails on the first `(member, rule, present)` whose member is present.
fn refuse_present(members: &[(&'static str, &'static str, bool)]) -> Result<(), RunnerErrorKind> {
    match members.iter().find(|(_, _, present)| *present) {
        Some(&(member, rule, _)) => Err(RunnerErrorKind::ExpectationNotAllowed { member, rule }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
