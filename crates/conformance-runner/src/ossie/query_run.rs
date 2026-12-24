//! Runs a prepared Apache Ossie case through `core` (CS-4.4, CS-4.6): the model is loaded over
//! the catalog schema built from the created tables (CS-4.4), the query envelope is compiled for the runner
//! security context (CS-4.5), and the plan's rows on the fixture are compared with the expected
//! table, the first error code with the expected one in a Layer 3 case, or any rejection accepted
//! in a Layer 2 case (CS-4.4, "Errors").

use duckdb::Connection;
use menura_contracts::types::audit_record;
use menura_core::{
    CompileOptions, CompileRequest, CompileResult, CompiledPlanDocument, Diagnostic, LoadOptions,
    compile_request, load,
};
use serde_json::Value;

use crate::diagnostic_check::describe;
use crate::execution::{ExecutionFailure, execute_plan};
use crate::ossie::catalog_schema::catalog_schema_document;
use crate::ossie::comparison::rows_mismatch;
use crate::ossie::expected::{ExpectedResult, ExpectedTable};
use crate::ossie::expected_json::JsonResult;
use crate::ossie::json_comparison::{json_result_mismatch, written_result};
use crate::ossie::outer_order::has_outer_order_by;
use crate::ossie::prepare::PreparedCase;

/// Why the case `case_key`, prepared as `prepared` on `connection`, does not pass, or `None`
/// when it passes.
pub(crate) fn query_mismatch(
    case_key: &str,
    prepared: &PreparedCase,
    connection: &Connection,
) -> Option<String> {
    let engine_version = match engine_version(connection) {
        Ok(version) => version,
        Err(error) => return Some(format!("the DuckDB version cannot be read: {error}")),
    };
    let catalog = catalog_schema_document(case_key, &engine_version, &prepared.created_tables);
    let handle = match load(
        prepared.model_text.as_bytes(),
        catalog.to_string().as_bytes(),
        None,
        &core_load_options(&prepared.load_options),
    ) {
        Ok(handle) => handle,
        Err(error) => {
            return Some(format!(
                "the model does not load: {}",
                describe(error.errors.first())
            ));
        }
    };
    let request = CompileRequest::new(CompileOptions::default(), prepared.result_binding);
    let result = compile_request(
        &handle,
        prepared.query.to_string().as_bytes(),
        prepared.security_context.to_string().as_bytes(),
        &request,
    )
    .result;
    match (&prepared.expected, result) {
        (_, CompileResult::Error(error)) => {
            error_mismatch(&prepared.expected, error.errors.first())
        }
        (ExpectedResult::Error(code), CompileResult::Plan(_)) => Some(format!(
            "the query compiles, but the case expects the error {code}"
        )),
        (ExpectedResult::Rejection, CompileResult::Plan(_)) => {
            Some("the query compiles, but the case expects it to be rejected".to_owned())
        }
        (ExpectedResult::Table(expected), CompileResult::Plan(plan)) => {
            plan_rows_mismatch(&plan, expected, ordered(&prepared.query), connection)
        }
        (ExpectedResult::Json(expected), CompileResult::Plan(plan)) => {
            plan_json_mismatch(&plan, expected, connection)
        }
        _ => Some("the compile result is one this runner does not know".to_owned()),
    }
}

/// Why a compilation that failed with the first error `first` does not match `expected`, or
/// `None` when it matches: a Layer 3 case expects that first error code, a Layer 2 case any
/// rejection (CS-4.4, "Errors"), and a table is never matched by an error.
fn error_mismatch(expected: &ExpectedResult, first: Option<&Diagnostic>) -> Option<String> {
    match expected {
        ExpectedResult::Error(code) => (first.map(|diagnostic| diagnostic.code.as_str())
            != Some(code.as_str()))
        .then(|| format!("the first error is {}, expected {code}", describe(first))),
        ExpectedResult::Rejection => None,
        ExpectedResult::Table(_) | ExpectedResult::Json(_) => {
            Some(format!("the query does not compile: {}", describe(first)))
        }
    }
}

/// Executes `plan` on `connection` and compares its rows with `expected`.
fn plan_rows_mismatch(
    plan: &CompiledPlanDocument,
    expected: &ExpectedTable,
    ordered: bool,
    connection: &Connection,
) -> Option<String> {
    match execute_plan(connection, plan) {
        Ok(rows) => rows_mismatch(&plan.result_schema, &rows, expected, ordered),
        Err(ExecutionFailure::Parameter(reason)) => {
            Some(format!("the plan cannot be bound: {reason}"))
        }
        Err(ExecutionFailure::Engine(message)) => {
            Some(format!("the plan fails on DuckDB: {message}"))
        }
    }
}

/// Executes `plan` on `connection`, writes its rows in the JSON result binding (EXE-3.5) and
/// compares them with `expected` (CS-4.4, "Expected JSON result").
fn plan_json_mismatch(
    plan: &CompiledPlanDocument,
    expected: &JsonResult,
    connection: &Connection,
) -> Option<String> {
    let written = match execute_plan(connection, plan) {
        Ok(rows) => written_result(&plan.result_schema, &rows),
        Err(ExecutionFailure::Parameter(reason)) => {
            return Some(format!("the plan cannot be bound: {reason}"));
        }
        Err(ExecutionFailure::Engine(message)) => {
            return Some(format!("the plan fails on DuckDB: {message}"));
        }
    };
    match written {
        Ok(written) => json_result_mismatch(&plan.result_schema, &written, expected),
        Err(reason) => Some(reason),
    }
}

/// Whether the SQL text of the query envelope has an outer `ORDER BY`.
fn ordered(query: &Value) -> bool {
    query
        .get("sql")
        .and_then(Value::as_str)
        .is_some_and(has_outer_order_by)
}

fn engine_version(connection: &Connection) -> Result<String, duckdb::Error> {
    connection.query_row("SELECT version()", [], |row| row.get(0))
}

/// The load options of CS-4.4 as the `load` call reads them.
fn core_load_options(options: &audit_record::LoadOptions) -> LoadOptions {
    let mut core_options = LoadOptions::default();
    core_options.model_name.clone_from(&options.model_name);
    core_options.ossie_format = options.ossie_format;
    core_options.grant_authenticated_to_all = options.grant_authenticated_to_all;
    core_options.namespace.clone_from(&options.namespace);
    core_options
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn diagnostic(code: &str) -> Diagnostic {
        Diagnostic::new(code, "m", None)
    }

    #[test]
    fn cs_4_4_a_layer_3_expected_error_whose_first_code_differs_fails() {
        let expected = ExpectedResult::Error("E_NO_PATH".to_owned());
        assert!(error_mismatch(&expected, Some(&diagnostic("E_NAME_NOT_FOUND"))).is_some());
        assert!(error_mismatch(&expected, None).is_some());
        assert_eq!(
            error_mismatch(&expected, Some(&diagnostic("E_NO_PATH"))),
            None
        );
    }

    #[test]
    fn cs_4_4_a_layer_2_expected_error_passes_on_any_rejection() {
        let expected = ExpectedResult::Rejection;
        assert_eq!(
            error_mismatch(&expected, Some(&diagnostic("EQRY-05"))),
            None
        );
        assert_eq!(
            error_mismatch(&expected, Some(&diagnostic("E_NAME_NOT_FOUND"))),
            None
        );
    }

    #[test]
    fn cs_4_6_the_row_order_is_compared_only_for_an_ordered_sql_query() {
        assert!(ordered(&json!({"sql": "SELECT a FROM m.d ORDER BY a"})));
        assert!(!ordered(&json!({"sql": "SELECT a FROM m.d"})));
        assert!(!ordered(&json!({"query": {"dimensions": ["d.a"]}})));
    }
}
