//! Nested queries of the SQL form (SQN): typing, special metrics, block boundaries in E5 and
//! the explanation, over the `sqj` and `ctx-share` conformance models.

use menura_core::{
    CompileOptions, CompileResult, CompiledPlanDocument, LoadOptions, OssieFormat, compile, load,
};

const SQJ_MODEL: &[u8] = include_bytes!("../../../conformance/models/sqj/model.yaml");
const SQJ_CATALOG: &[u8] = include_bytes!("../../../conformance/models/sqj/catalog-schema.json");
const SQJ_ANALYST: &[u8] = include_bytes!("../../../conformance/models/sqj/contexts/analyst.json");
const SHARE_MODEL: &[u8] = include_bytes!("../../../conformance/models/ctx-share/model.yaml");
const SHARE_CATALOG: &[u8] =
    include_bytes!("../../../conformance/models/ctx-share/catalog-schema.json");
const SHARE_ANALYST: &[u8] =
    include_bytes!("../../../conformance/models/ctx-share/contexts/analyst.json");

/// The plan of `sql` over the `sqj` model for `analyst`, or the first error code.
fn sqj(sql: &str) -> Result<CompiledPlanDocument, String> {
    compiled(
        SQJ_MODEL,
        SQJ_CATALOG,
        SQJ_ANALYST,
        OssieFormat::Development,
        sql,
    )
}

/// The plan of `sql` over the `ctx-share` model for `analyst`, or the first error code.
fn share(sql: &str) -> Result<CompiledPlanDocument, String> {
    let format = LoadOptions::default().ossie_format;
    compiled(SHARE_MODEL, SHARE_CATALOG, SHARE_ANALYST, format, sql)
}

fn compiled(
    model: &[u8],
    catalog: &[u8],
    context: &[u8],
    ossie_format: OssieFormat,
    sql: &str,
) -> Result<CompiledPlanDocument, String> {
    let mut options = LoadOptions::default();
    options.ossie_format = ossie_format;
    let handle = load(model, catalog, None, &options).map_err(|error| format!("{error:?}"))?;
    let query = serde_json::json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "UTC",
        "sql": sql,
    });
    let query = serde_json::to_vec(&query).map_err(|error| error.to_string())?;
    match compile(&handle, &query, context, &CompileOptions::default()).result {
        CompileResult::Plan(plan) => Ok(*plan),
        CompileResult::Error(error) => Err(error
            .errors
            .first()
            .map_or_else(String::new, |diagnostic| diagnostic.code.clone())),
        other => Err(format!("an unexpected result: {other:?}")),
    }
}

#[test]
fn sqn_3_6_a_scalar_subquery_is_nullable_and_has_the_type_of_its_item() {
    let plan = sqj(
        "SELECT d.deptno, (SELECT AGG(e.average_sal) FROM sqj.emp AS e WHERE e.deptno = d.deptno) \
         AS average, AGG(d.dept_count) AS departments FROM sqj.dept AS d GROUP BY d.deptno",
    )
    .unwrap();
    let average = &plan.result_schema[1];
    assert_eq!(average.name, "average");
    assert!(average.nullable);
    let direct = sqj("SELECT AGG(average_sal) AS average FROM sqj.emp").unwrap();
    assert_eq!(average.logical_type, direct.result_schema[0].logical_type);
}

#[test]
fn sqn_3_6_a_scalar_subquery_compared_with_text_is_a_typing_error() {
    let error = sqj("SELECT deptno, AGG(emp_count) AS n FROM sqj.emp \
         WHERE ename > (SELECT AGG(average_sal) FROM sqj.emp) GROUP BY deptno")
    .unwrap_err();
    assert_eq!(error, "E0F-03");
}

#[test]
fn sqn_3_9_a_context_metric_in_a_nested_block_with_a_join_follows_sqj_3_4() {
    let plan = share(
        "WITH joined AS (SELECT c.region, o.sales_share_of_all AS share \
         FROM ctx_share.orders AS o JOIN ctx_share.customers AS c ON o.customer_id = c.customer_id) \
         SELECT region, AGG(share) AS share FROM joined GROUP BY region",
    )
    .unwrap();
    let codes: Vec<Option<&str>> = plan
        .explanation
        .iter()
        .map(|entry| entry.code.as_deref())
        .collect();
    assert!(codes.contains(&Some("SQN-3.3")));
    assert!(codes.contains(&Some("E4-8.2")));
}

#[test]
fn sqn_3_9_a_context_metric_through_a_substituted_relation_without_join_is_accepted() {
    let plan = share(
        "WITH placed AS (SELECT status, sales_share_of_all AS share FROM ctx_share.orders) \
         SELECT status, AGG(share) AS share FROM placed GROUP BY status",
    );
    assert!(plan.is_ok(), "{plan:?}");
}

#[test]
fn sqn_7_1_a_filter_on_a_nested_column_stays_above_the_nested_query() {
    let plan = sqj(
        "SELECT d.dname, AGG(d.dept_count) AS departments FROM sqj.dept AS d \
         JOIN (SELECT deptno, AGG(sum_sal) AS payroll FROM sqj.emp GROUP BY deptno) AS t \
         ON d.deptno = t.deptno WHERE t.payroll > 9000 GROUP BY d.dname",
    )
    .unwrap();
    let aggregate = plan.sql.find("AS \"payroll\"").unwrap();
    let filter = plan.sql.find("\"T.PAYROLL\" >").unwrap();
    let join = plan.sql.find("INNER JOIN").unwrap();
    assert!(aggregate < join && join < filter, "{}", plan.sql);
}

#[test]
fn sqn_7_4_subjects_inside_nested_queries_carry_their_path() {
    let plan = sqj(
        "WITH staff AS (SELECT deptno, sum_sal AS payroll FROM sqj.emp) \
         SELECT d.dname, AGG(d.dept_count) AS departments FROM sqj.dept AS d \
         JOIN (SELECT deptno, AGG(payroll) AS payroll FROM staff GROUP BY deptno) AS t \
         ON d.deptno = t.deptno \
         WHERE d.deptno > (SELECT AGG(x.emp_count) FROM sqj.emp AS x) GROUP BY d.dname",
    )
    .unwrap();
    let subjects: Vec<(&str, &str, &str)> = plan
        .explanation
        .iter()
        .map(|entry| {
            (
                entry.code.as_deref().unwrap_or_default(),
                entry.subject.as_deref().unwrap_or_default(),
                entry.decision.as_str(),
            )
        })
        .collect();
    assert!(
        subjects.contains(&("SQN-3.3", "derived:t/relation:staff", "substituted")),
        "{subjects:?}"
    );
    assert!(
        subjects.contains(&("SQN-4.8", "relation:subquery:1", "lookup")),
        "{subjects:?}"
    );
    assert!(
        subjects
            .iter()
            .all(|(_, subject, _)| !subject.contains('$')),
        "{subjects:?}"
    );
}

#[test]
fn sqn_4_4_a_top_level_query_over_a_value_cte_without_agg_returns_its_rows() {
    let plan =
        sqj("WITH staff AS (SELECT job, deptno FROM sqj.emp) SELECT job FROM staff").unwrap();
    let names: Vec<&str> = plan
        .result_schema
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(names, ["job"]);
}

#[test]
fn sqn_3_4_a_measure_column_in_the_top_level_result_is_eqry_16() {
    let error = sqj(
        "WITH staff AS (SELECT job, sum_sal AS payroll FROM sqj.emp) \
         SELECT job, payroll FROM staff",
    )
    .unwrap_err();
    assert_eq!(error, "EQRY-16");
}

#[test]
fn sqn_5_2_a_number_and_a_text_column_have_no_common_type() {
    let error = sqj("SELECT deptno FROM sqj.emp UNION ALL SELECT dname FROM sqj.dept").unwrap_err();
    assert_eq!(error, "EQRY-17");
}

#[test]
fn sqn_6_2_a_window_function_inside_an_expression_reads_the_fields_of_its_block() {
    let plan = sqj(
        "SELECT \"e\".ename, 2 * (\"e\".sal - MIN(\"e\".sal) OVER (PARTITION BY \"e\".deptno)) \
         AS above_lowest FROM sqj.emp AS \"e\"",
    )
    .unwrap();
    let names: Vec<&str> = plan
        .result_schema
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(names, ["ename", "above_lowest"]);
}

/// Queries with grouping sets in every form a block can take: ordinary aggregates alone or
/// beside `AGG(…)` terms, `GROUPING (…)`, `HAVING`, `DISTINCT`, window functions, scalar
/// subqueries, CTEs, derived tables, set operators and `LIMIT`.
const GROUPING_SETS_QUERIES: &[&str] = &[
    "SELECT deptno, COUNT(*) AS staff FROM sqj.emp GROUP BY ROLLUP (deptno)",
    "SELECT deptno, job, COUNT(*) AS staff FROM sqj.emp GROUP BY CUBE (deptno, job)",
    "SELECT deptno, AGG(sum_sal) AS payroll, AVG(sal) AS average FROM sqj.emp \
     GROUP BY ROLLUP (deptno)",
    "SELECT deptno, job, SUM(sal) AS paid, GROUPING(deptno, job) AS level FROM sqj.emp \
     GROUP BY GROUPING SETS ((deptno, job), (deptno), ())",
    "SELECT deptno, AGG(sum_sal) AS payroll, COUNT(*) AS staff, GROUPING(deptno) AS level \
     FROM sqj.emp GROUP BY ROLLUP (deptno) HAVING COUNT(*) > 4",
    "SELECT DISTINCT deptno, MAX(sal) AS top FROM sqj.emp GROUP BY ROLLUP (deptno)",
    "SELECT deptno, COUNT(*) AS staff, SUM(COUNT(*)) OVER () AS everyone FROM sqj.emp \
     GROUP BY ROLLUP (deptno)",
    "SELECT deptno, (SELECT AGG(d.dept_count) FROM sqj.dept AS d WHERE d.deptno = e.deptno) \
     AS departments FROM sqj.emp AS e GROUP BY ROLLUP (deptno)",
    "SELECT deptno, COUNT(*) AS staff, (SELECT AGG(d.dept_count) FROM sqj.dept AS d \
     WHERE d.deptno = e.deptno) AS departments FROM sqj.emp AS e GROUP BY ROLLUP (deptno)",
    "SELECT deptno, COUNT(*) AS staff FROM sqj.emp AS e WHERE sal > \
     (SELECT AGG(t.sum_sal) / 100 FROM sqj.emp AS t) GROUP BY ROLLUP (deptno)",
    "WITH pay AS (SELECT deptno, COUNT(*) AS staff FROM sqj.emp GROUP BY ROLLUP (deptno)) \
     SELECT deptno, staff FROM pay",
    "SELECT deptno, staff FROM (SELECT deptno, AGG(sum_sal) AS payroll, COUNT(*) AS staff \
     FROM sqj.emp GROUP BY ROLLUP (deptno)) AS pay",
    "SELECT deptno, COUNT(*) AS staff FROM sqj.emp GROUP BY ROLLUP (deptno) UNION ALL \
     SELECT deptno, COUNT(*) AS staff FROM sqj.dept GROUP BY deptno",
    "SELECT deptno, COUNT(*) AS staff, GROUPING(deptno) AS level FROM sqj.emp \
     GROUP BY ROLLUP (deptno) ORDER BY level, deptno LIMIT 2",
];

#[test]
fn sqg_1_2_no_query_with_grouping_sets_and_nesting_reaches_e_internal() {
    for sql in GROUPING_SETS_QUERIES {
        assert!(sqj(sql).is_ok(), "`{sql}` gives {:?}", sqj(sql).err());
    }
}
