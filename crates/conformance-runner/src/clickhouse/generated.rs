//! The rows of a plan on `ClickHouse` for the generated differential test (CS-4.7): the
//! relations of a prepared `DuckDB` database are copied into a fresh session, the plan runs
//! there, and the copied tables are dropped.

use std::path::Path;

use duckdb::Connection;
use menura_core::CompiledPlanDocument;

use super::parameters::parameter_texts;
use super::results::result_cells;
use super::server::ClickhouseServer;
use super::tables::{drop_fixture, load_fixture};
use crate::cells::Cell;

/// The cells of the rows `plan` returns on `server`, in the fresh session `session_id`, over
/// the relations of the catalog schema in `model_folder` filled with the rows `duckdb` holds.
///
/// # Errors
///
/// Why the session, the copy, the execution or the reading of the rows fails.
pub(crate) fn rows_on_clickhouse(
    server: &ClickhouseServer,
    session_id: String,
    (model_folder, duckdb): (&Path, &Connection),
    plan: &CompiledPlanDocument,
) -> Result<Vec<Vec<Cell>>, String> {
    let session = server
        .open_session(session_id)
        .map_err(|failure| failure.describe())?;
    let loaded = load_fixture(&session, model_folder, duckdb)?;
    let output = parameter_texts(&plan.parameters).and_then(|parameters| {
        session
            .execute(&plan.sql, &parameters)
            .map_err(|failure| failure.describe())
    });
    let dropped = drop_fixture(&session, &loaded);
    let cells = result_cells(&plan.result_schema, &output?)?;
    dropped.map(|()| cells)
}
