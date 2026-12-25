//! Runs the vendored Apache Ossie suites of `conformance/ossie/` through the runner (CS-3, CS-4).

#![expect(
    clippy::disallowed_methods,
    reason = "A2: the test reads the conformance directory, like the runner itself"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use menura_conformance_runner::case::RuleId;
use menura_conformance_runner::ossie::check_layout;
use menura_conformance_runner::{CaseStatus, Report, run};

fn conformance_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

/// The report of `just conformance ossie`, run once for every test of this file.
fn ossie_report() -> Result<&'static Report, &'static String> {
    static REPORT: OnceLock<Result<Report, String>> = OnceLock::new();
    REPORT
        .get_or_init(|| run(&conformance_directory(), Some("ossie")).map_err(|e| e.to_string()))
        .as_ref()
}

/// The number of `ost` scripts of `suite`; each gives at least one case (CS-4.4).
fn scripts(suite: &str) -> usize {
    let folder = conformance_directory().join("ossie").join(suite);
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "ost")
        })
        .count()
}

fn suite_cases(report: &Report, suite: &str) -> usize {
    let prefix = format!("{suite}/");
    report
        .cases
        .iter()
        .filter(|case| case.id.as_str().starts_with(&prefix))
        .count()
}

/// The Layer 2 cases the 0.5.0 slice compiles (issue #382), `a15`, which arrived at 4d70c2a
/// and is in the same subset, the join cases of 1.6.0 (SQJ, issue #879), and the error cases
/// that pass on any rejection (CS-4.4, "Errors"), and the `MIN` and `MAX` cases that arrived at
/// 5847888, which must pass (CS-4.6), and the cases of queries without `AGG(…)`, ordinary
/// aggregates, set operators, `DISTINCT` and window functions of 1.8.0 (SQN, issue #1002).
const PASSING_QUERY_CASES: [&str; 77] = [
    "query/a01_grand_total",
    "query/a02_measure_per_group",
    "query/a03_where_before_measure",
    "query/a05_scalar_ops_on_measure_values",
    "query/a06_nulls_follow_aggregate",
    "query/a07_empty_input_set",
    "query/a08_group_by_all_skips_measures",
    "query/a09_rollup_not_average_of_averages",
    "query/a10_cte_passes_measures_through",
    "query/a11_agg_in_where_subquery",
    "query/a12_aggregate_over_agg_values",
    "query/a13_nested_ctes_pass_measures_through",
    "query/a14_agg_in_correlated_subquery",
    "query/a15_null_measure_propagates",
    "query/a16_filtered_window_total",
    "query/b01_many_to_one_no_fan_out",
    "query/b02_filter_on_joined_relation",
    "query/b03_top_n_join_as_filter",
    "query/b04_one_side_counted_once",
    "query/b05_manager_counted_once#B5",
    "query/b05_manager_counted_once#B5a",
    "query/b06_range_join_fan_out",
    "query/b07_three_way_join_fan_out",
    "query/b08_many_to_many_chasm_trap#B8",
    "query/b08_many_to_many_chasm_trap#B8a",
    "query/b08_many_to_many_chasm_trap#B8b",
    "query/b09_inner_join_matched_rows#B9",
    "query/b09_inner_join_matched_rows#B9a",
    "query/b10_left_join_null_padding#B10",
    "query/b10_left_join_null_padding#B10a",
    "query/b11_right_join_keeps_non_managers#B11",
    "query/b11_right_join_keeps_non_managers#B11a",
    "query/b12_full_join_each_row_once#B12",
    "query/b12_full_join_each_row_once#B12a",
    "query/b13_cross_join_no_inflation#B13",
    "query/b13_cross_join_no_inflation#B13a",
    "query/b14_ratio_across_relations",
    "query/b15_left_join_changes_ratio",
    "query/b16_on_filter_keeps_left_rows",
    "query/b17_left_join_empty_group",
    "query/b18_filter_restricts_one_side_measure",
    "query/b19_nonunique_filter_no_fan_out",
    "query/b20_having_on_one_side_measure",
    "query/date_time_construction#1",
    "query/date_time_construction#2",
    "query/date_time_construction#3",
    "query/date_time_construction#4",
    "query/dayofweek_iso#1",
    "query/dayofweek_iso#2",
    "query/dayofweek_iso#3",
    "query/decimal_division",
    "query/distinct_join",
    "query/e01_semantic_model_not_a_relation",
    "query/greatest_least_null#1",
    "query/greatest_least_null#3",
    "query/integer_true_division#1",
    "query/integer_true_division#2",
    "query/integer_true_division#3",
    "query/integer_true_division#4",
    "query/is_distinct_from#1",
    "query/is_distinct_from#2",
    "query/join_without_measures#1",
    "query/join_without_measures#2",
    "query/join_without_measures#4",
    "query/join_without_measures#8",
    "query/lag_lead",
    "query/min_max#1",
    "query/min_max#2",
    "query/numeric_semantics#1",
    "query/numeric_semantics#2",
    "query/numeric_semantics#3",
    "query/numeric_semantics#4",
    "query/ranking#1",
    "query/ranking#2",
    "query/sample_population",
    "query/starts_with_ends_with",
    "query/trim_spaces",
];

#[test]
fn oss_2_3_every_vendored_case_is_reported() {
    let report = ossie_report().unwrap();
    assert_eq!(suite_cases(report, "wide_table"), scripts("wide_table"));
    assert!(suite_cases(report, "query") >= scripts("query"));
    assert_eq!(
        report.cases.len(),
        suite_cases(report, "wide_table")
            + suite_cases(report, "query")
            + suite_cases(report, "portability")
    );
    assert!(!report.has_failures(), "{}", report.render());
}

#[test]
fn cs_4_4_each_case_of_a_script_with_several_cases_has_its_case_id() {
    let report = ossie_report().unwrap();
    let ids: Vec<&str> = report
        .cases
        .iter()
        .map(|case| case.id.as_str())
        .filter(|id| id.starts_with("query/b08_many_to_many_chasm_trap"))
        .collect();
    assert_eq!(
        ids,
        [
            "query/b08_many_to_many_chasm_trap#B8",
            "query/b08_many_to_many_chasm_trap#B8a",
            "query/b08_many_to_many_chasm_trap#B8b",
        ]
    );
}

#[test]
fn cs_4_4_the_cases_of_a_script_without_case_ids_are_keyed_by_position() {
    let report = ossie_report().unwrap();
    let ids: Vec<&str> = report
        .cases
        .iter()
        .map(|case| case.id.as_str())
        .filter(|id| id.starts_with("query/dayofweek_iso"))
        .collect();
    assert_eq!(
        ids,
        [
            "query/dayofweek_iso#1",
            "query/dayofweek_iso#2",
            "query/dayofweek_iso#3",
        ]
    );
}

#[test]
fn cs_4_6_the_query_cases_the_slice_compiles_pass() {
    let report = ossie_report().unwrap();
    for id in PASSING_QUERY_CASES {
        let case = report
            .cases
            .iter()
            .find(|case| case.id.as_str() == id)
            .unwrap();
        assert_eq!(case.status, CaseStatus::Passed, "{id}");
    }
}

#[test]
fn oss_2_4_every_other_query_case_is_reported_pending() {
    let report = ossie_report().unwrap();
    for case in &report.cases {
        let id = case.id.as_str();
        if PASSING_QUERY_CASES.contains(&id)
            || id.starts_with("wide_table/")
            || id.starts_with("portability/")
        {
            continue;
        }
        assert!(
            matches!(case.status, CaseStatus::Pending(_)),
            "{} is {:?}",
            case.id,
            case.status
        );
    }
}

/// The number of elements under test of every variant of the portability ladder (OSS-2.7):
/// 15 variants, 30 elements.
const PORTABILITY_ELEMENTS: usize = 30;

#[test]
fn oss_2_7_every_element_of_the_ladder_is_run_through_migrate_and_describe() {
    let report = ossie_report().unwrap();
    let ladder: Vec<_> = report
        .cases
        .iter()
        .filter(|case| case.id.as_str().starts_with("portability/"))
        .collect();
    assert_eq!(ladder.len(), 2 * PORTABILITY_ELEMENTS);
    for function in ["/migrate", "/describe"] {
        let count = ladder
            .iter()
            .filter(|case| case.id.as_str().ends_with(function))
            .count();
        assert_eq!(count, PORTABILITY_ELEMENTS, "{function}");
    }
    for case in ladder {
        assert_eq!(case.status, CaseStatus::Passed, "{}", case.id);
    }
}

#[test]
fn oss_2_4b_every_layer_3_case_is_run_and_compared() {
    let report = ossie_report().unwrap();
    let wide_table: Vec<_> = report
        .cases
        .iter()
        .filter(|case| case.id.as_str().starts_with("wide_table/"))
        .collect();
    assert_eq!(wide_table.len(), scripts("wide_table"));
    for case in wide_table {
        match &case.status {
            CaseStatus::Passed => {}
            CaseStatus::Pending(reason) => assert!(
                reason.contains("(OSS-2.4): "),
                "{} is pending without a comparison: {reason}",
                case.id
            ),
            CaseStatus::Failed(reason) => panic!("{} fails: {reason}", case.id),
        }
    }
}

#[test]
fn oss_2_4a_the_layer_3_cases_that_pass_are_no_longer_listed() {
    let report = ossie_report().unwrap();
    assert!(
        report
            .cases
            .iter()
            .filter(|case| case.id.as_str().starts_with("wide_table/"))
            .any(|case| case.status == CaseStatus::Passed),
        "no Layer 3 case passes"
    );
}

#[test]
fn cs_4_4_wide_table_cases_are_reported_under_their_rules() {
    let report = ossie_report().unwrap();
    let case = report
        .cases
        .iter()
        .find(|case| case.id.as_str() == "wide_table/e24_ambiguous_path_dimension")
        .unwrap();
    let rules: Vec<&str> = case.rules.iter().map(RuleId::as_str).collect();
    assert_eq!(rules, ["CS-4.4", "OSS-2.3"]);
}

#[test]
fn cs_4_6_query_cases_are_reported_under_their_rules() {
    let report = ossie_report().unwrap();
    let case = report
        .cases
        .iter()
        .find(|case| case.id.as_str() == "query/a01_grand_total")
        .unwrap();
    let rules: Vec<&str> = case.rules.iter().map(RuleId::as_str).collect();
    assert_eq!(rules, ["CS-4.6", "OSS-2.3"]);
}

#[test]
fn cs_4_1_a_run_without_area_does_not_judge_the_ossie_suites() {
    let report = run(&conformance_directory(), None).unwrap();
    assert!(!report.cases.is_empty());
    assert!(
        report
            .cases
            .iter()
            .all(|case| !case.rules.iter().any(|rule| rule.as_str() == "OSS-2.3"))
    );
}

#[test]
fn cs_4_1_the_layout_of_the_ossie_folder_is_valid() {
    check_layout(&conformance_directory().join("ossie")).unwrap();
}

#[test]
fn cs_3_1_the_suites_are_vendored_at_the_tracked_commit() {
    let text = fs::read_to_string(conformance_directory().join("ossie/upstream.json")).unwrap();
    let upstream: serde_json::Value = serde_json::from_str(&text).unwrap();
    let commit = upstream["tracked_commit"].as_str().unwrap();
    assert!(commit.starts_with("438b953"));
    assert_eq!(commit.len(), 40);
}

#[test]
fn cs_4_5_the_runner_context_is_the_one_of_the_specification() {
    let text =
        fs::read_to_string(conformance_directory().join("ossie/runner-context.json")).unwrap();
    let context: serde_json::Value = serde_json::from_str(&text).unwrap();
    let expected = serde_json::json!({
        "contract": "menura.security_context",
        "contract_version": "1.1.0",
        "subject": "conformance-runner",
        "roles": [],
        "attributes": {}
    });
    assert_eq!(context, expected);
}
