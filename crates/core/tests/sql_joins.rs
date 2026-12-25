//! The result schema of a SQL-form query with a join (SQJ-6.3), over the `sqj` conformance
//! model.

use menura_core::{CompileOptions, CompileResult, LoadOptions, OssieFormat, compile, load};

const MODEL: &[u8] = include_bytes!("../../../conformance/models/sqj/model.yaml");
const CATALOG_SCHEMA: &[u8] = include_bytes!("../../../conformance/models/sqj/catalog-schema.json");
const ANALYST: &[u8] = include_bytes!("../../../conformance/models/sqj/contexts/analyst.json");

/// The nullability of each result column of the query `sql`, by output name, or why it does
/// not compile.
fn nullable(sql: &str) -> Result<Vec<(String, bool)>, String> {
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
    let compilation = compile(&handle, &query, ANALYST, &CompileOptions::default());
    match compilation.result {
        CompileResult::Plan(plan) => Ok(plan
            .result_schema
            .iter()
            .map(|column| (column.name.clone(), column.nullable))
            .collect()),
        CompileResult::Error(error) => Err(format!("`{sql}` does not compile: {error:?}")),
        _ => Err(format!("`{sql}` gives an unexpected result")),
    }
}

#[test]
fn sqj_6_3_a_dimension_of_a_paddable_instance_is_nullable() {
    let columns = nullable(
        "SELECT d.dname, e.job, AGG(e.emp_count) AS n FROM sqj.emp AS e \
         LEFT JOIN sqj.dept AS d ON e.deptno = d.deptno GROUP BY d.dname, e.job",
    )
    .unwrap();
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
    )
    .unwrap();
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
    )
    .unwrap();
    assert_eq!(columns.first(), Some(&("department".to_owned(), true)));
}

#[test]
fn sqj_6_3_an_inner_join_keeps_the_nullability_of_the_field() {
    let columns = nullable(
        "SELECT d.dname, AGG(e.emp_count) AS n FROM sqj.emp AS e \
         JOIN sqj.dept AS d ON e.deptno = d.deptno GROUP BY d.dname",
    )
    .unwrap();
    assert_eq!(columns.first(), Some(&("dname".to_owned(), false)));
}
