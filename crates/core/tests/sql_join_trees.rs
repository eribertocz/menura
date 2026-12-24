//! Join trees of the SQL form from 1.8.0 (SQJ-2.9 to SQJ-2.11) through `core`, over the `sqj`
//! conformance model: the explanation (SQJ-6.5), the rewrites of E5 (SQJ-7.11) and the
//! `ClickHouse` check of an outer join (SQJ-8.4).

use menura_contracts::types::common::Decision;
use menura_core::{
    CompileOptions, CompileResult, Dialect, LoadOptions, OssieFormat, compile, load,
};

const MODEL: &[u8] = include_bytes!("../../../conformance/models/sqj/model.yaml");
const CATALOG_SCHEMA: &[u8] = include_bytes!("../../../conformance/models/sqj/catalog-schema.json");
const ANALYST: &[u8] = include_bytes!("../../../conformance/models/sqj/contexts/analyst.json");

/// A department with the pets of its employees, the employees and pets padded together.
const PARENTHESIZED: &str = "SELECT d.dname, AGG(d.dept_count) AS departments, \
     AGG(p.pet_count) AS pets FROM sqj.dept AS d LEFT JOIN (sqj.emp AS e JOIN sqj.pet AS p \
     ON p.empno = e.empno) ON e.deptno = d.deptno GROUP BY d.dname";

/// The result of compiling `sql` with `dialect`, or why the model or the query cannot be read.
fn compiled(sql: &str, dialect: Dialect) -> Result<CompileResult, String> {
    let mut options = LoadOptions::default();
    options.ossie_format = OssieFormat::Development;
    let handle =
        load(MODEL, CATALOG_SCHEMA, None, &options).map_err(|error| format!("{error:?}"))?;
    let query = serde_json::json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "UTC",
        "sql": sql,
    });
    let query = serde_json::to_vec(&query).map_err(|error| error.to_string())?;
    let mut options = CompileOptions::default();
    options.dialect = dialect;
    Ok(compile(&handle, &query, ANALYST, &options).result)
}

/// The explanation of the plan of `sql`, or why it does not compile.
fn explanation(sql: &str) -> Result<Vec<Decision>, String> {
    match compiled(sql, Dialect::Duckdb)? {
        CompileResult::Plan(plan) => Ok(plan.explanation),
        CompileResult::Error(error) => Err(format!("`{sql}` does not compile: {error:?}")),
        other => Err(format!("`{sql}` gives an unknown result: {other:?}")),
    }
}

/// The entries of `entries` whose code is `code`, as (subject, decision, reason).
fn entries(entries: &[Decision], code: &str) -> Vec<(String, String, String)> {
    entries
        .iter()
        .filter(|entry| entry.code.as_deref() == Some(code))
        .map(|entry| {
            (
                entry.subject.clone().unwrap_or_default(),
                entry.decision.clone(),
                entry.reason.clone(),
            )
        })
        .collect()
}

#[test]
fn sqj_6_5_join_entries_are_in_join_order_with_the_joined_relation_as_subject() {
    let joins = entries(&explanation(PARENTHESIZED).unwrap(), "SQJ-4.2");
    let subjects: Vec<(&str, &str)> = joins
        .iter()
        .map(|(subject, decision, _)| (subject.as_str(), decision.as_str()))
        .collect();
    assert_eq!(
        subjects,
        vec![("relation:p", "inner join"), ("relation:e", "left join")]
    );
    let reason = joins.get(1).map(|(_, _, reason)| reason.as_str());
    assert!(
        reason.is_some_and(|reason| reason.contains("EMP_TO_DEPT") && reason.contains("pads e, p")),
        "{reason:?}"
    );
}

#[test]
fn sqj_6_5_the_cross_join_of_a_comma_is_explained_with_the_first_relation_of_its_right_input() {
    let joins = entries(
        &explanation(
            "SELECT d.dname, AGG(e.emp_count) AS n FROM sqj.emp AS e, sqj.dept AS d \
             WHERE e.deptno = d.deptno GROUP BY d.dname",
        )
        .unwrap(),
        "SQJ-4.2",
    );
    assert_eq!(joins.len(), 1);
    let (subject, decision, reason) = joins.first().cloned().unwrap_or_default();
    assert_eq!(
        (subject.as_str(), decision.as_str()),
        ("relation:d", "cross join")
    );
    assert!(reason.contains("follows no relationship"), "{reason}");
}

#[test]
fn sqj_6_5_a_using_join_is_explained_as_its_on_join() {
    let using = explanation(
        "SELECT d.loc, AGG(e.emp_count) AS n FROM sqj.emp AS e LEFT JOIN sqj.dept AS d \
         USING (deptno) GROUP BY d.loc",
    )
    .unwrap();
    let on = explanation(
        "SELECT d.loc, AGG(e.emp_count) AS n FROM sqj.emp AS e LEFT JOIN sqj.dept AS d \
         ON e.deptno = d.deptno GROUP BY d.loc",
    )
    .unwrap();
    assert_eq!(using, on);
}

#[test]
fn sqj_7_11_no_deduplication_merge_or_summary_rewrite_is_considered_for_a_join_tree() {
    let codes: Vec<String> = explanation(PARENTHESIZED)
        .unwrap()
        .into_iter()
        .filter_map(|entry| entry.code)
        .filter(|code| code.starts_with("E5-"))
        .collect();
    assert!(codes.is_empty(), "{codes:?}");
}

#[test]
fn sqj_7_11_an_unused_left_join_is_removed_only_when_its_right_input_is_one_relation() {
    let removed = entries(
        &explanation(
            "SELECT d.dname, AGG(d.dept_count) AS n FROM sqj.dept AS d LEFT JOIN (sqj.emp AS e \
             LEFT JOIN sqj.pet AS p ON p.empno = e.empno) ON e.deptno = d.deptno GROUP BY d.dname",
        )
        .unwrap(),
        "E5-3.1",
    );
    let subjects: Vec<&str> = removed
        .iter()
        .map(|(subject, decision, _)| {
            assert_eq!(decision, "applied");
            subject.as_str()
        })
        .collect();
    assert_eq!(subjects, vec!["relation:p"]);
}

#[test]
fn sqj_8_4_clickhouse_checks_an_outer_join_between_its_two_inputs() {
    assert!(matches!(
        compiled(PARENTHESIZED, Dialect::Clickhouse).unwrap(),
        CompileResult::Plan(_)
    ));
    let refused = compiled(
        "SELECT d.dname, AGG(d.dept_count) AS n FROM sqj.dept AS d LEFT JOIN (sqj.emp AS e \
         JOIN sqj.pet AS p ON p.empno = e.empno) ON e.sal > d.deptno GROUP BY d.dname",
        Dialect::Clickhouse,
    )
    .unwrap();
    let CompileResult::Error(error) = refused else {
        panic!("an outer join without an equality between its inputs compiles on ClickHouse");
    };
    let first = error.errors.first().expect("one diagnostic");
    assert_eq!(first.code, "E6-01");
    assert!(first.message.contains("relation `e`"), "{}", first.message);
}

#[test]
fn sqj_8_4_a_using_join_is_never_written_as_using() {
    for dialect in [Dialect::Duckdb, Dialect::Clickhouse] {
        let CompileResult::Plan(plan) = compiled(
            "SELECT d.dname, AGG(e.emp_count) AS n FROM sqj.emp AS e FULL JOIN sqj.dept AS d \
             USING (deptno) GROUP BY d.dname",
            dialect,
        )
        .unwrap() else {
            panic!("the USING join compiles");
        };
        assert!(!plan.sql.contains("USING"), "{}", plan.sql);
    }
}
