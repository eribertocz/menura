//! The generated differential test (CS-4.7): the query of an input set is compiled for each
//! dialect, its plan is executed on the dialect's engine, and the rows are compared under
//! CS-2.4, in any order, with those of the oracle, the reference evaluation of the query over
//! the generated rows. The SQL text is never compared.
//!
//! An input set whose query the oracle declines, or that does not compile with an expected
//! error, is not compared. A divergence is never classified here: it fails, with the dialect
//! and the kind of difference only, never a value of the input set (THR-5.3), and is
//! reproduced and classified as a differential case (CS-4.8).

use std::path::PathBuf;

use duckdb::Connection;
use menura_core::{CompiledPlanDocument, Dialect};

use crate::clickhouse::{ClickhouseServer, rows_on_clickhouse};
use crate::csv_rows::{CsvField, CsvRows};
use crate::database::prepare_database;
use crate::execution::execute_plan;
use crate::fixture::ModelFixture;
use crate::properties::check::Violation;
use crate::properties::check::compilation::{Compiled, compile_documents_for};
use crate::properties::input::{InputSet, Value};
use crate::properties::reference::{Evaluated, evaluate_query};
use crate::properties::render::{Documents, SCHEMA, date_text, decimal_text, render};
use crate::row_comparison::{Comparison, cell_rows_mismatch, rows_mismatch};

/// The error codes with which `ClickHouse` declines a query `DuckDB` compiles (E6-7.1,
/// E6-7.12).
const CLICKHOUSE_DECLINES: [&str; 2] = ["E6-01", "E_UNSUPPORTED_QUERY"];

/// The name of the dialect `duckdb` in a divergence.
const DUCKDB: &str = "DuckDB";

/// The name of the dialect `clickhouse` in a divergence.
const CLICKHOUSE: &str = "ClickHouse";

/// What the differential test did with an input set that holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Differential {
    /// The oracle declines the query: nothing is compared.
    Declined,
    /// The query does not compile, with an error other than `E_INTERNAL`: nothing is compared.
    NotCompiled,
    /// The `DuckDB` rows equal the oracle's, and `ClickHouse` declines the query with an error
    /// of E6-7.1 or E6-7.12, so its rows are not compared.
    ClickhouseDeclined,
    /// The rows of every dialect run equal those of the oracle.
    Agreed,
}

/// Where the plan for `ClickHouse` runs: the server and the name of a fresh session.
pub struct ClickhouseTarget<'server> {
    /// The server.
    pub server: &'server ClickhouseServer,
    /// The name of the session, unique to the input set.
    pub session_id: String,
}

/// An input set that fails the differential test, on one dialect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialectViolation {
    /// The dialect whose compilation or rows fail: `DuckDB` or `ClickHouse`.
    pub dialect: &'static str,
    /// Why, without any value of the input set.
    pub violation: Violation,
}

/// The differential test of `input` on `DuckDB`, then on `ClickHouse` when `clickhouse` is
/// given.
///
/// # Errors
///
/// The [`DialectViolation`] when a plan returns rows other than the oracle's, when a
/// compilation returns `E_INTERNAL`, when `ClickHouse` fails to compile a query `DuckDB`
/// compiles with an error other than those of E6-7.1 and E6-7.12, or when a plan does not
/// execute.
pub fn check_differential(
    input: &InputSet,
    clickhouse: Option<ClickhouseTarget<'_>>,
) -> Result<Differential, DialectViolation> {
    let Evaluated::Rows(oracle) = evaluate_query(input) else {
        return Ok(Differential::Declined);
    };
    let documents = render(input);
    let on_duckdb = |violation| DialectViolation {
        dialect: DUCKDB,
        violation,
    };
    let Some(plan) = plan_for(&documents, Dialect::Duckdb).map_err(on_duckdb)? else {
        return Ok(Differential::NotCompiled);
    };
    let duckdb = duckdb_database(input, &documents).map_err(on_duckdb)?;
    compare_on_duckdb(&duckdb, &plan, &oracle).map_err(on_duckdb)?;
    let Some(target) = clickhouse else {
        return Ok(Differential::Agreed);
    };
    compare_on_clickhouse(target, (&documents, &duckdb), &oracle).map_err(|violation| {
        DialectViolation {
            dialect: CLICKHOUSE,
            violation,
        }
    })
}

/// The `DuckDB` database of CS-4.2 holding the generated rows of `input`.
fn duckdb_database(input: &InputSet, documents: &Documents) -> Result<Connection, Violation> {
    let fixture = ModelFixture {
        sources: input
            .datasets
            .iter()
            .map(|dataset| format!("{SCHEMA}.{}", dataset.name))
            .collect(),
        data_script: documents.data_sql.clone(),
    };
    prepare_database(&fixture)
        .map_err(|_| violation("abort", "the generated data script does not run"))
}

/// Compares the rows of `plan` on `duckdb` with the oracle's.
fn compare_on_duckdb(
    duckdb: &Connection,
    plan: &CompiledPlanDocument,
    oracle: &[Vec<Value>],
) -> Result<(), Violation> {
    let actual =
        execute_plan(duckdb, plan).map_err(|_| violation("abort", "the plan does not execute"))?;
    let expected = expected_rows(plan, oracle)?;
    match rows_mismatch(
        &plan.result_schema,
        &actual,
        &expected,
        Comparison::any_order(),
    ) {
        Some(_) => Err(violation("rows", "the rows differ from the oracle's")),
        None => Ok(()),
    }
}

/// Compiles `documents` for `ClickHouse` and compares the rows of its plan, run over a copy of
/// the relations of `duckdb`, with the oracle's.
fn compare_on_clickhouse(
    target: ClickhouseTarget<'_>,
    (documents, duckdb): (&Documents, &Connection),
    oracle: &[Vec<Value>],
) -> Result<Differential, Violation> {
    let plan = match compile_documents_for(documents, Dialect::Clickhouse) {
        Compiled::Plan(plan) => plan,
        Compiled::Error { code, .. } if CLICKHOUSE_DECLINES.contains(&code.as_str()) => {
            return Ok(Differential::ClickhouseDeclined);
        }
        Compiled::Error { code, .. } => {
            return Err(violation(&code, "the query compiles for `DuckDB` only"));
        }
    };
    let folder = catalog_folder(&target.session_id, documents)?;
    let cells = rows_on_clickhouse(target.server, target.session_id, (&folder, duckdb), &plan);
    let removed = std::fs::remove_dir_all(&folder);
    let cells = cells.map_err(|_| violation("abort", "the plan does not execute"))?;
    removed.map_err(|_| violation("abort", "the catalog folder cannot be removed"))?;
    let expected = expected_rows(&plan, oracle)?;
    match cell_rows_mismatch(
        &plan.result_schema,
        &cells,
        &expected,
        Comparison::any_order(),
    ) {
        Some(_) => Err(violation("rows", "the rows differ from the oracle's")),
        None => Ok(Differential::Agreed),
    }
}

/// The plan of `documents` for `dialect`; `None` when the compilation fails with an error
/// other than `E_INTERNAL`.
fn plan_for(
    documents: &Documents,
    dialect: Dialect,
) -> Result<Option<Box<CompiledPlanDocument>>, Violation> {
    match compile_documents_for(documents, dialect) {
        Compiled::Plan(plan) => Ok(Some(plan)),
        Compiled::Error { code, .. } if code == "E_INTERNAL" => {
            Err(violation(&code, "the compilation failed"))
        }
        Compiled::Error { .. } => Ok(None),
    }
}

/// The rows of the oracle as the `rows` of a case (CS-2.4a), under the output names of
/// `plan`.
fn expected_rows(plan: &CompiledPlanDocument, oracle: &[Vec<Value>]) -> Result<CsvRows, Violation> {
    let width = plan.result_schema.len();
    if oracle.iter().any(|row| row.len() != width) {
        return Err(violation(
            "rows",
            "the plan returns another number of columns than the oracle",
        ));
    }
    Ok(CsvRows {
        header: plan
            .result_schema
            .iter()
            .map(|column| column.name.clone())
            .collect(),
        rows: oracle
            .iter()
            .map(|row| row.iter().map(field).collect())
            .collect(),
    })
}

/// `value` as a field of a `rows` file (CS-2.4a).
fn field(value: &Value) -> CsvField {
    match value {
        Value::Null => CsvField::Null,
        Value::Integer(number) => CsvField::Unquoted(number.to_string()),
        Value::Decimal(hundredths) => CsvField::Unquoted(decimal_text(*hundredths)),
        Value::Text(text) => CsvField::Quoted(text.clone()),
        Value::Date(day) => CsvField::Unquoted(date_text(*day)),
    }
}

/// A fresh folder named after `session_id` holding the catalog schema of `documents`, which
/// the copy to `ClickHouse` reads.
fn catalog_folder(session_id: &str, documents: &Documents) -> Result<PathBuf, Violation> {
    let folder = std::env::temp_dir().join(session_id);
    std::fs::create_dir_all(&folder)
        .and_then(|()| {
            std::fs::write(
                folder.join("catalog-schema.json"),
                &documents.catalog_schema,
            )
        })
        .map_err(|_| violation("abort", "the catalog folder cannot be written"))?;
    Ok(folder)
}

fn violation(code: &str, reason: &str) -> Violation {
    Violation {
        code: code.to_owned(),
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::generate;

    #[test]
    fn cs_4_7_duckdb_agrees_with_the_oracle_on_the_first_input_sets_of_seed_1() {
        let mut agreed = 0;
        for index in 0..32 {
            let outcome = check_differential(&generate(1, index), None);
            assert!(outcome.is_ok(), "input set {index}: {outcome:?}");
            agreed += usize::from(outcome == Ok(Differential::Agreed));
        }
        assert!(agreed >= 8, "{agreed} input sets compared");
    }

    #[test]
    fn cs_4_7_oracle_values_are_written_as_rows_fields() {
        assert_eq!(field(&Value::Null), CsvField::Null);
        assert_eq!(
            field(&Value::Decimal(-5)),
            CsvField::Unquoted("-0.05".to_owned())
        );
        assert_eq!(
            field(&Value::Text(String::new())),
            CsvField::Quoted(String::new())
        );
        assert_eq!(
            field(&Value::Date(1)),
            CsvField::Unquoted("2026-01-01".to_owned())
        );
    }
}
