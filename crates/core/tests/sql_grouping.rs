//! The outputs of a SQL-form query with grouping sets (SQG-4.2, SQG-6, E4-3.18), over the
//! `sqj` and `ctx-to-date` conformance models.

use menura_core::{
    CompileOptions, CompileResult, CompiledPlanDocument, Handle, LoadOptions, OssieFormat, compile,
    load,
};

const SQJ_MODEL: &[u8] = include_bytes!("../../../conformance/models/sqj/model.yaml");
const SQJ_CATALOG_SCHEMA: &[u8] =
    include_bytes!("../../../conformance/models/sqj/catalog-schema.json");
const SQJ_ANALYST: &[u8] = include_bytes!("../../../conformance/models/sqj/contexts/analyst.json");
const TO_DATE_MODEL: &[u8] = include_bytes!("../../../conformance/models/ctx-to-date/model.yaml");
const TO_DATE_CATALOG_SCHEMA: &[u8] =
    include_bytes!("../../../conformance/models/ctx-to-date/catalog-schema.json");
const TO_DATE_ANALYST: &[u8] =
    include_bytes!("../../../conformance/models/ctx-to-date/contexts/analyst.json");

fn sqj() -> Result<Handle, String> {
    let mut options = LoadOptions::default();
    options.ossie_format = OssieFormat::Development;
    load(SQJ_MODEL, SQJ_CATALOG_SCHEMA, None, &options).map_err(|error| format!("{error:?}"))
}

fn compile_sql(handle: &Handle, context: &[u8], sql: &str) -> Result<CompileResult, String> {
    let query = serde_json::json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "UTC",
        "sql": sql,
    });
    let query = serde_json::to_vec(&query).map_err(|error| error.to_string())?;
    Ok(compile(handle, &query, context, &CompileOptions::default()).result)
}

fn plan(sql: &str) -> Result<Box<CompiledPlanDocument>, String> {
    match compile_sql(&sqj()?, SQJ_ANALYST, sql)? {
        CompileResult::Plan(plan) => Ok(plan),
        CompileResult::Error(error) => Err(format!("`{sql}` does not compile: {error:?}")),
        other => Err(format!("`{sql}` gives an unknown result: {other:?}")),
    }
}

/// The nullability of each result column, by output name.
fn nullable(plan: &CompiledPlanDocument) -> Vec<(String, bool)> {
    plan.result_schema
        .iter()
        .map(|column| (column.name.clone(), column.nullable))
        .collect()
}

#[test]
fn sqg_6_1_a_key_absent_from_a_set_is_nullable() {
    let plan = plan(
        "SELECT e.deptno, e.job, AGG(e.emp_count) AS n FROM sqj.emp AS e \
         GROUP BY e.deptno, ROLLUP (e.job)",
    )
    .unwrap();
    assert_eq!(
        nullable(&plan),
        vec![
            ("deptno".to_owned(), false),
            ("job".to_owned(), true),
            ("n".to_owned(), false),
        ]
    );
}

#[test]
fn sqg_6_1_a_grouping_item_is_a_metric_and_a_lone_term_is_an_integer_never_null() {
    let plan = plan(
        "SELECT e.deptno, GROUPING (e.deptno) AS g, \
         CASE WHEN GROUPING (e.deptno) = 1 THEN NULL ELSE 'one' END AS level, \
         AGG(e.emp_count) AS n FROM sqj.emp AS e GROUP BY ROLLUP (e.deptno)",
    )
    .unwrap();
    assert_eq!(
        nullable(&plan),
        vec![
            ("deptno".to_owned(), true),
            ("g".to_owned(), false),
            ("level".to_owned(), true),
            ("n".to_owned(), false),
        ]
    );
    let grouping = &plan.result_schema[1];
    for column in &plan.result_schema[1..] {
        assert_eq!(serde_json::to_value(column.role).unwrap(), "metric");
    }
    assert_eq!(
        serde_json::to_value(plan.result_schema[0].role).unwrap(),
        "dimension"
    );
    assert_eq!(
        serde_json::to_value(&grouping.logical_type).unwrap()["kind"],
        "integer"
    );
}

#[test]
fn sqg_6_2_an_entry_equal_to_an_earlier_one_is_recorded_once() {
    let plan = plan(
        "SELECT d.dname, e.job, AGG(e.sum_sal) AS sal FROM sqj.emp AS e \
         JOIN sqj.dept AS d ON e.deptno = d.deptno GROUP BY ROLLUP (d.dname, e.job)",
    )
    .unwrap();
    let entries: Vec<_> = plan
        .explanation
        .iter()
        .map(|entry| (&entry.code, &entry.subject, &entry.decision, &entry.reason))
        .collect();
    for (index, entry) in entries.iter().enumerate() {
        assert!(!entries[..index].contains(entry), "{entry:?} is repeated");
    }
    assert!(!entries.is_empty());
}

#[test]
fn sqg_6_3_lineage_is_the_union_over_the_sets_and_a_grouping_item_reads_no_input() {
    let plan = plan(
        "SELECT e.job, GROUPING (e.job) AS g, AGG(e.sum_sal) AS sal FROM sqj.emp AS e \
         GROUP BY ROLLUP (e.job)",
    )
    .unwrap();
    let lineage = |output: &str| {
        plan.lineage
            .iter()
            .find(|lineage| lineage.output == output)
            .unwrap()
    };
    assert!(lineage("g").model_inputs.is_empty(), "{:?}", lineage("g"));
    // Only the reads that restrict the rows of every column (PLN-4.5) remain.
    let job_inputs = &lineage("job").physical_inputs;
    assert!(
        lineage("g")
            .physical_inputs
            .iter()
            .all(|input| job_inputs.contains(input))
    );
    assert!(lineage("g").physical_inputs.len() < job_inputs.len());
    assert!(!lineage("job").model_inputs.is_empty());
    assert!(!lineage("sal").model_inputs.is_empty());
}

#[test]
fn sqg_6_5_the_same_query_gives_the_same_bytes() {
    let sql = "SELECT e.deptno, e.job, GROUPING (e.deptno, e.job) AS g, AGG(e.emp_count) AS n \
               FROM sqj.emp AS e WHERE e.sal > 1000 GROUP BY CUBE (e.deptno, e.job)";
    let first = serde_json::to_vec(&plan(sql).unwrap()).unwrap();
    let second = serde_json::to_vec(&plan(sql).unwrap()).unwrap();
    assert_eq!(first, second);
}

#[test]
fn e4_3_18_the_concatenate_reads_its_inputs_in_the_order_of_the_sets() {
    let plan = plan(
        "SELECT e.deptno, e.job, AGG(e.emp_count) AS n FROM sqj.emp AS e \
         GROUP BY GROUPING SETS ((e.job), (e.deptno, e.job), ())",
    )
    .unwrap();
    assert_eq!(plan.sql.matches("UNION ALL").count(), 2);
    let two_sets = self::plan(
        "SELECT e.deptno, AGG(e.emp_count) AS n FROM sqj.emp AS e GROUP BY ROLLUP (e.deptno) \
         ORDER BY e.deptno NULLS LAST",
    )
    .unwrap();
    assert_eq!(two_sets.sql.matches("UNION ALL").count(), 1);
}

#[test]
fn sqg_4_2_an_error_of_one_set_names_the_set() {
    let handle = load(
        TO_DATE_MODEL,
        TO_DATE_CATALOG_SCHEMA,
        None,
        &LoadOptions::default(),
    )
    .unwrap();
    let result = compile_sql(
        &handle,
        TO_DATE_ANALYST,
        "SELECT order_date AS day, AGG(sales_ytd) AS sales_ytd FROM ctx_to_date.orders \
         GROUP BY ROLLUP (order_date)",
    )
    .unwrap();
    let CompileResult::Error(error) = result else {
        panic!("the query compiles");
    };
    let first = &error.errors[0];
    assert_eq!(first.code, "E4-02");
    assert!(
        first
            .message
            .ends_with("(in the grouping set () of GROUP BY)"),
        "{}",
        first.message
    );
}

#[test]
fn sqg_4_2_an_error_of_every_set_is_reported_for_the_first_without_naming_it() {
    let handle = load(
        TO_DATE_MODEL,
        TO_DATE_CATALOG_SCHEMA,
        None,
        &LoadOptions::default(),
    )
    .unwrap();
    let result = compile_sql(
        &handle,
        TO_DATE_ANALYST,
        "SELECT order_date AS first_day, order_date AS second_day, AGG(sales_ytd) AS sales_ytd \
         FROM ctx_to_date.orders GROUP BY GROUPING SETS ((1, 2), (1, 2))",
    )
    .unwrap();
    let CompileResult::Error(error) = result else {
        panic!("the query compiles");
    };
    let first = &error.errors[0];
    assert_eq!(first.code, "E4-02");
    assert!(!first.message.contains("grouping set"), "{}", first.message);
}

#[test]
fn sqg_3_2_a_typing_problem_of_a_grouping_item_has_its_e0f_code() {
    let result = compile_sql(
        &sqj().unwrap(),
        SQJ_ANALYST,
        "SELECT e.deptno, UPPER(GROUPING (e.deptno)) AS g, AGG(e.emp_count) AS n \
         FROM sqj.emp AS e GROUP BY ROLLUP (e.deptno)",
    )
    .unwrap();
    let CompileResult::Error(error) = result else {
        panic!("the query compiles");
    };
    let first = &error.errors[0];
    assert!(first.code.starts_with("E0F-"), "{first:?}");
    assert_eq!(first.location.as_ref().unwrap().pointer, "/sql");
}

#[test]
fn sqg_3_5_a_key_of_every_set_needs_no_grouping_item_in_the_ordering() {
    let plan = plan(
        "SELECT e.deptno, e.job, GROUPING (e.job) AS g, AGG(e.emp_count) AS n \
         FROM sqj.emp AS e GROUP BY e.deptno, ROLLUP (e.job) \
         ORDER BY e.deptno, e.job NULLS LAST, g LIMIT 5",
    )
    .unwrap();
    assert_eq!(plan.result_schema.len(), 4);
}

#[test]
fn sqg_3_5_only_a_lone_grouping_term_completes_the_ordering() {
    let result = compile_sql(
        &sqj().unwrap(),
        SQJ_ANALYST,
        "SELECT e.deptno, GROUPING (e.deptno) + 1 AS g, AGG(e.emp_count) AS n \
         FROM sqj.emp AS e GROUP BY ROLLUP (e.deptno) ORDER BY e.deptno, g LIMIT 5",
    )
    .unwrap();
    let CompileResult::Error(error) = result else {
        panic!("the query compiles");
    };
    assert_eq!(error.errors[0].code, "EQRY-04");
}
