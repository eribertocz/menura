//! The result schema of a SQL-form query with a join (SQJ-6.3), over the `sqj` conformance
//! model.

use menura_core::{CompileOptions, CompileResult, LoadOptions, OssieFormat, compile, load};

const MODEL: &[u8] = include_bytes!("../../../conformance/models/sqj/model.yaml");
const CATALOG_SCHEMA: &[u8] = include_bytes!("../../../conformance/models/sqj/catalog-schema.json");
const ANALYST: &[u8] = include_bytes!("../../../conformance/models/sqj/contexts/analyst.json");

/// The nullability of each result column of the query `sql`, by output name.
fn nullable(sql: &str) -> Vec<(String, bool)> {
    let options = LoadOptions {
        ossie_format: OssieFormat::Development,
        ..LoadOptions::default()
    };
    let handle = load(MODEL, CATALOG_SCHEMA, None, &options).expect("the model loads");
    let query = serde_json::json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "UTC",
        "sql": sql,
    });
    let query = serde_json::to_vec(&query).expect("the query serializes");
    let compilation = compile(&handle, &query, ANALYST, &CompileOptions::default());
    let CompileResult::Plan(plan) = compilation.result else {
        panic!("`{sql}` compiles: {:?}", compilation.result);
    };
    plan.result_schema
        .iter()
        .map(|column| (column.name.clone(), column.nullable))
        .collect()
}

#[test]
fn sqj_6_3_a_dimension_of_a_paddable_instance_is_nullable() {
    let columns = nullable(
        "SELECT d.dname, e.job, AGG(e.emp_count) AS n FROM sqj.emp AS e \
         LEFT JOIN sqj.dept AS d ON e.deptno = d.deptno GROUP BY d.dname, e.job",
    );
    assert_eq!(
        columns,
        vec![
            ("dname".to_owned(), true),
            ("job".to_owned(), false),
            ("n".to_owned(), false),
        ]
    );
}

#[test]
fn sqj_6_3_a_right_join_pads_the_relations_before_it() {
    let columns = nullable(
        "SELECT e.job, d.dname, AGG(d.dept_count) AS n FROM sqj.emp AS e \
         RIGHT JOIN sqj.dept AS d ON e.deptno = d.deptno GROUP BY e.job, d.dname",
    );
    assert_eq!(
        columns,
        vec![
            ("job".to_owned(), true),
            ("dname".to_owned(), false),
            ("n".to_owned(), false),
        ]
    );
}

#[test]
fn sqj_6_3_an_expression_dimension_reads_padded_fields_as_nullable() {
    let columns = nullable(
        "SELECT UPPER(d.dname) AS department, AGG(e.emp_count) AS n FROM sqj.emp AS e \
         FULL JOIN sqj.dept AS d ON e.deptno = d.deptno GROUP BY 1",
    );
    assert_eq!(columns.first(), Some(&("department".to_owned(), true)));
}

#[test]
fn sqj_6_3_an_inner_join_keeps_the_nullability_of_the_field() {
    let columns = nullable(
        "SELECT d.dname, AGG(e.emp_count) AS n FROM sqj.emp AS e \
         JOIN sqj.dept AS d ON e.deptno = d.deptno GROUP BY d.dname",
    );
    assert_eq!(columns.first(), Some(&("dname".to_owned(), false)));
}
