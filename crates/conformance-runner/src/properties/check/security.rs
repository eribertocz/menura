//! T6, the security property: the rows of the compiled plan on the full database equal, as a
//! multiset (CS-2.4), the rows of the same query compiled without row policies and executed on
//! the reduced database, which holds only V(D) of every dataset D computed by the reference
//! evaluation.

use duckdb::types::Value;
use menura_contracts::types::compiled_plan::ResultColumn;
use menura_core::CompiledPlanDocument;

use crate::database::prepare_database;
use crate::execution::execute_plan;
use crate::fixture::ModelFixture;
use crate::properties::check::Violation;
use crate::properties::check::compilation::{Compiled, compile_documents};
use crate::properties::input::InputSet;
use crate::properties::reference::reduced_input_set;
use crate::properties::render::{Documents, SCHEMA, render};
use crate::row_comparison::{Comparison, cells_mismatch, cells_of_actual};

/// The violation of T6 by `input`, if any. A compilation with policies that fails passes when
/// its first error code is not `E_INTERNAL` (PLN-5.1a); one that succeeds while the compilation
/// without policies fails is a violation.
#[must_use]
pub fn check_security(input: &InputSet) -> Option<Violation> {
    let full = render(input);
    let compiled = compile_documents(&full);
    let plan = match compiled {
        Compiled::Plan(plan) => plan,
        Compiled::Error { code, .. } if code == "E_INTERNAL" => {
            return Some(violation(&code, "the compilation with row policies failed"));
        }
        Compiled::Error { .. } => return None,
    };
    let reduced = render(&reduced_input_set(input).without_policies());
    let reference = match compile_documents(&reduced) {
        Compiled::Plan(plan) => plan,
        Compiled::Error { code, .. } => {
            return Some(violation(
                &code,
                "the compilation without row policies failed, the one with them succeeded",
            ));
        }
    };
    let actual = match rows_of(&full, input, &plan) {
        Ok(rows) => rows,
        Err(violation) => return Some(violation),
    };
    let expected = match rows_of(&reduced, input, &reference) {
        Ok(rows) => rows,
        Err(violation) => return Some(violation),
    };
    compare(
        (&plan.result_schema, &actual),
        (&reference.result_schema, &expected),
    )
}

/// The rows `plan` returns on a fresh database built from the data script of `documents`.
fn rows_of(
    documents: &Documents,
    input: &InputSet,
    plan: &CompiledPlanDocument,
) -> Result<Vec<Vec<Value>>, Violation> {
    let fixture = ModelFixture {
        sources: input
            .datasets
            .iter()
            .map(|dataset| format!("{SCHEMA}.{}", dataset.name))
            .collect(),
        data_script: documents.data_sql.clone(),
    };
    let connection = prepare_database(&fixture).map_err(|_| {
        violation(
            "abort",
            "the generated data script does not run on `DuckDB`",
        )
    })?;
    execute_plan(&connection, plan)
        .map_err(|_| violation("abort", "a compiled plan does not execute on `DuckDB`"))
}

/// The violation when the two plans return different rows or output names.
fn compare(
    (schema, rows): (&[ResultColumn], &[Vec<Value>]),
    (reference_schema, reference_rows): (&[ResultColumn], &[Vec<Value>]),
) -> Option<Violation> {
    let names = |columns: &[ResultColumn]| -> Vec<String> {
        columns.iter().map(|column| column.name.clone()).collect()
    };
    if names(schema) != names(reference_schema) {
        return Some(violation(
            "rows",
            "the two plans have different output names",
        ));
    }
    let cells = cells_of_actual(schema, rows);
    let reference_cells = cells_of_actual(reference_schema, reference_rows);
    let (Ok(cells), Ok(reference_cells)) = (cells, reference_cells) else {
        return Some(violation(
            "rows",
            "a plan returns a value its result schema cannot read",
        ));
    };
    cells_mismatch(&cells, &reference_cells, Comparison::any_order()).map(|_| {
        violation(
            "rows",
            "the rows with row policies differ from those of V(D) without them",
        )
    })
}

fn violation(code: &str, reason: &str) -> Violation {
    Violation {
        code: code.to_owned(),
        reason: reason.to_owned(),
    }
}
