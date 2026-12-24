//! Tests of CS-2.6e and of the gate of CS-2.6h on `asserts`.

use std::fs;

use super::*;
use crate::case_file::{parse_case, parse_case_requiring};

const CASE: &str = "
id: sample-plan-001
rules: [CS-2.2, CS-2.12]
asserts:
  CS-2.2: {checks: [rows], note: the plan is executed and its rows compared}
  CS-2.12: {checks: [explanation, outcome], note: the explanation codes are compared in order}
model: sample
security_context: analyst.json
query: {contract: menura.query}
expect:
  outcome: plan
  rows: expected.csv
  explanation: [E4-4.1]
";

fn asserts_problem(text: &str) -> AssertsProblem {
    match parse_case(text) {
        Err(RunnerErrorKind::Asserts(problem)) => problem,
        other => panic!("expected an asserts problem, got {other:?}"),
    }
}

fn rule(text: &str) -> RuleId {
    RuleId::new(text)
}

#[test]
fn cs_2_6e_reads_the_entry_of_every_rule() {
    let case = parse_case(CASE).unwrap();
    let asserts = case.asserts.unwrap();
    let entry = &asserts[&rule("CS-2.12")];
    assert_eq!(
        entry.checks,
        vec![EvidenceMember::Explanation, EvidenceMember::Outcome]
    );
    assert_eq!(entry.note, "the explanation codes are compared in order");
}

#[test]
fn cs_2_6e_fails_a_case_without_asserts_once_required() {
    let text = CASE.replace(
        "asserts:\n  CS-2.2: {checks: [rows], note: the plan is executed and its rows compared}\n  \
         CS-2.12: {checks: [explanation, outcome], note: the explanation codes are compared in order}\n",
        "",
    );
    assert!(parse_case(&text).unwrap().asserts.is_none());
    assert!(matches!(
        parse_case_requiring(&text, AssertsRequirement::Required),
        Err(RunnerErrorKind::Asserts(AssertsProblem::Missing))
    ));
    assert!(parse_case_requiring(CASE, AssertsRequirement::Required).is_ok());
}

#[test]
fn cs_2_6e_fails_a_key_that_is_not_in_rules() {
    let text = CASE.replace("rules: [CS-2.2, CS-2.12]", "rules: [CS-2.2]");
    assert_eq!(
        asserts_problem(&text),
        AssertsProblem::KeyNotInRules(rule("CS-2.12"))
    );
}

#[test]
fn cs_2_6e_fails_a_rule_without_an_entry() {
    let text = CASE.replace(
        "rules: [CS-2.2, CS-2.12]",
        "rules: [CS-2.2, CS-2.12, CS-2.4]",
    );
    assert_eq!(
        asserts_problem(&text),
        AssertsProblem::RuleWithoutKey(rule("CS-2.4"))
    );
}

#[test]
fn cs_2_6e_compares_keys_with_rules_as_written() {
    let text = CASE.replace("rules: [CS-2.2, CS-2.12]", "rules: [CS-2.2, cs-2.12]");
    assert_eq!(
        asserts_problem(&text),
        AssertsProblem::KeyNotInRules(rule("CS-2.12"))
    );
}

#[test]
fn cs_2_6e_fails_empty_checks() {
    let text = CASE.replace("{checks: [rows],", "{checks: [],");
    assert_eq!(
        asserts_problem(&text),
        AssertsProblem::EmptyChecks(rule("CS-2.2"))
    );
}

#[test]
fn cs_2_6e_fails_a_checked_member_the_case_does_not_have() {
    let text = CASE.replace("{checks: [rows],", "{checks: [rows, sql],");
    assert_eq!(
        asserts_problem(&text),
        AssertsProblem::AbsentMember {
            rule: rule("CS-2.2"),
            member: "sql"
        }
    );
    let oracle = CASE.replace("{checks: [rows],", "{checks: [oracle],");
    assert_eq!(
        asserts_problem(&oracle),
        AssertsProblem::AbsentMember {
            rule: rule("CS-2.2"),
            member: "oracle"
        }
    );
    let with_oracle = oracle.replace("model: sample", "model: sample\noracle: reference.sql");
    assert!(parse_case(&with_oracle).is_ok());
}

#[test]
fn cs_2_6e_treats_an_empty_warnings_list_as_absent() {
    let text = CASE.replace("{checks: [rows],", "{checks: [warnings],");
    let empty = text.replace(
        "  rows: expected.csv\n",
        "  rows: expected.csv\n  warnings: []\n",
    );
    assert_eq!(
        asserts_problem(&empty),
        AssertsProblem::AbsentMember {
            rule: rule("CS-2.2"),
            member: "warnings"
        }
    );
    let listed = text.replace(
        "  rows: expected.csv\n",
        "  rows: expected.csv\n  warnings: [W0F-01]\n",
    );
    assert!(parse_case(&listed).is_ok());
}

#[test]
fn cs_2_6e_fails_a_member_name_outside_the_list() {
    let text = CASE.replace("{checks: [rows],", "{checks: [row_order],");
    assert!(matches!(
        parse_case(&text),
        Err(RunnerErrorKind::Malformed(_))
    ));
}

#[test]
fn cs_2_6e_fails_an_entry_without_note_or_with_an_unknown_member() {
    let missing = CASE.replace(", note: the plan is executed and its rows compared}", "}");
    assert!(matches!(
        parse_case(&missing),
        Err(RunnerErrorKind::Malformed(_))
    ));
    let unknown = CASE.replace("{checks: [rows],", "{checks: [rows], reason: x,");
    assert!(matches!(
        parse_case(&unknown),
        Err(RunnerErrorKind::Malformed(_))
    ));
}

#[test]
fn cs_2_6e_fails_an_empty_note() {
    let text = CASE.replace(
        "note: the plan is executed and its rows compared}",
        "note: ' '}",
    );
    assert_eq!(
        asserts_problem(&text),
        AssertsProblem::EmptyNote(rule("CS-2.2"))
    );
}

#[test]
fn cs_2_6e_fails_a_note_of_more_than_200_characters() {
    let at_limit = "é".repeat(200);
    let text = CASE.replace("the plan is executed and its rows compared", &at_limit);
    assert!(parse_case(&text).is_ok());
    let over = CASE.replace(
        "the plan is executed and its rows compared",
        &"a".repeat(201),
    );
    assert_eq!(
        asserts_problem(&over),
        AssertsProblem::NoteTooLong(rule("CS-2.2"))
    );
}

#[test]
fn cs_2_6h_requires_asserts_only_under_a_folder_with_the_gate_file() {
    let root = std::env::temp_dir().join(format!("asserts-gate-{}", std::process::id()));
    let case_path = root.join("conformance/cases/sample/sample-plan-001.yaml");
    fs::create_dir_all(case_path.parent().unwrap()).unwrap();
    assert_eq!(
        AssertsRequirement::for_case_file(&case_path),
        AssertsRequirement::WhenPresent
    );
    fs::create_dir_all(root.join("spec")).unwrap();
    fs::write(root.join("spec/review-only.txt"), "").unwrap();
    assert_eq!(
        AssertsRequirement::for_case_file(&case_path),
        AssertsRequirement::Required
    );
    fs::remove_dir_all(&root).unwrap();
}
