//! Substitution of pass-through relations changes no result (SQN-3.3): on generated input sets
//! (T9), the SQL-form query read through a pass-through CTE returns the rows of its
//! hand-substituted form.

use duckdb::types::Value;
use serde_json::json;

use crate::cells::Cell;
use crate::database::prepare_database;
use crate::execution::execute_plan;
use crate::fixture::ModelFixture;
use crate::properties::check::compilation::{Compiled, compile_documents};
use crate::properties::generate;
use crate::properties::input::{InputSet, Query};
use crate::properties::render::{Documents, SCHEMA, render};
use crate::row_comparison::{Comparison, cells_mismatch, cells_of_actual};

/// The query envelope of the SQL text `sql`.
fn envelope(sql: &str) -> String {
    json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "UTC",
        "sql": sql,
    })
    .to_string()
}

/// The two forms of the SQL query of `input`, filtered by its first grouped field being not
/// NULL: read through a pass-through CTE, then substituted by hand.
fn forms(input: &InputSet) -> Option<(String, String)> {
    let Query::Sql {
        dataset,
        group_by,
        metrics,
    } = &input.query
    else {
        return None;
    };
    let first = group_by.first()?;
    let filter = format!("t.{first} IS NOT NULL");
    let qualified = |prefix: &str| -> Vec<String> {
        group_by
            .iter()
            .map(|field| format!("{prefix}.{field}"))
            .collect()
    };
    let aggregates = |prefix: &str| -> Vec<String> {
        metrics
            .iter()
            .map(|metric| format!("AGG({prefix}.{metric}) AS {metric}"))
            .collect()
    };
    let outer = |prefix: &str| -> String {
        let mut items = qualified(prefix);
        items.extend(aggregates(prefix));
        items.join(", ")
    };
    let mut carried = qualified("t");
    carried.extend(metrics.iter().map(|metric| format!("t.{metric}")));
    let through_cte = format!(
        "WITH c AS (SELECT {} FROM {SCHEMA}.{dataset} AS t WHERE {filter}) \
         SELECT {} FROM c GROUP BY {}",
        carried.join(", "),
        outer("c"),
        qualified("c").join(", ")
    );
    let substituted = format!(
        "SELECT {} FROM {SCHEMA}.{dataset} AS t WHERE {filter} GROUP BY {}",
        outer("t"),
        qualified("t").join(", ")
    );
    Some((through_cte, substituted))
}

/// The result rows of `query` over the documents of `input`, as compared cells, or why it does
/// not compile or run, its first error code first.
fn rows(input: &InputSet, documents: &Documents, query: &str) -> Result<Vec<Vec<Cell>>, String> {
    let documents = Documents {
        query: envelope(query),
        ..documents.clone()
    };
    let plan = match compile_documents(&documents) {
        Compiled::Plan(plan) => plan,
        Compiled::Error { code, message } => return Err(format!("{code}: {message}")),
    };
    let fixture = ModelFixture {
        sources: input
            .datasets
            .iter()
            .map(|dataset| format!("{SCHEMA}.{}", dataset.name))
            .collect(),
        data_script: documents.data_sql.clone(),
    };
    let connection = prepare_database(&fixture).map_err(|error| format!("{error:?}"))?;
    let values: Vec<Vec<Value>> =
        execute_plan(&connection, &plan).map_err(|error| format!("{error:?}"))?;
    cells_of_actual(&plan.result_schema, &values)
}

#[test]
fn sqn_3_3_substitution_changes_no_result_on_generated_inputs() {
    let mut compared = 0;
    for index in 0..64 {
        let input = generate(1, index);
        let Some((through_cte, substituted)) = forms(&input) else {
            continue;
        };
        let documents = render(&input);
        let expected = rows(&input, &documents, &substituted);
        let actual = rows(&input, &documents, &through_cte);
        match (&expected, &actual) {
            (Ok(expected), Ok(actual)) => {
                let mismatch = cells_mismatch(actual, expected, Comparison::any_order());
                assert_eq!(mismatch, None, "input set {index}: `{through_cte}`");
                compared += 1;
            }
            (Err(expected), Err(actual)) => {
                let code = |text: &str| text.split(':').next().map(str::to_owned);
                assert_eq!(code(actual), code(expected), "input set {index}");
            }
            _ => panic!(
                "input set {index}: `{through_cte}` gives {actual:?}, its substituted form {expected:?}"
            ),
        }
    }
    assert!(compared >= 4, "{compared} input sets compared");
}
