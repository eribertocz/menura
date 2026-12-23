//! Stage E6: generates `DuckDB` SQL from an optimized plan.
//!
//! [`generate_sql`] writes one read-only statement with one common table expression per plan
//! node, in plan order (E6-4.1, E6-4.4), binds every query and security value as a positional
//! parameter (E6-4.2) and builds the result schema (PLN-1). All `DuckDB` knowledge lives here
//! (E6-3.2). [`generate_check_sql`] writes the query of an integrity check from its logical
//! plan with the same steps (CHK-4.2).

#![forbid(unsafe_code)]

mod additivity_error;
mod body;
mod catalog_index;
mod check;
mod check_types;
mod comparison_trace;
mod coverage;
mod day;
mod deduplicate;
mod error;
mod expression;
mod filter;
mod full_join;
mod identifiers;
mod instant;
mod join;
mod join_keys;
mod lookup;
mod ordered_rows;
mod output;
mod parameters;
mod period_range;
mod periods;
mod population;
mod rank;
mod relation_join;
mod result_schema;
mod scan;
mod semi_join;
mod shifted_filter;
mod snapshot;
mod source_columns;
mod steps;
mod stitch;
mod temporal_semi_join;
mod to_date;
mod types;
mod values;
mod window;

pub use check::{
    CheckInputs, GeneratedCheckSql, PeriodicCheck, SnapshotCheck, SnapshotTime,
    TemporalOrphansCheck, ValidityCheck, VersionRange, generate_check_sql,
    generate_periodic_check_sql, generate_snapshot_check_sql, generate_temporal_orphans_check_sql,
    generate_validity_check_sql,
};
pub use check_types::check_column_type;
pub use comparison_trace::{ComparisonBindings, FilterBindings, SideBindings};
pub use error::{GenerateError, InvariantViolation};
pub use output::GeneratedSql;

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::catalog_index::CatalogIndex;
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use crate::body::{SelectBody, statement};
use crate::catalog_index::CatalogView;
use crate::expression::Environment;
use crate::steps::{StepWriter, pass_through};

/// Generates the `DuckDB` SQL of `plan`, the optimized plan of `query`, over `model` and its
/// admitted `catalog` schema, read through `catalog_index` ([`CatalogIndex::new`] of `catalog`,
/// built once per loaded model), for the user of `security`.
///
/// The plan follows the 0.3.0 conventions: a `Scan` projects fields of its dataset by name,
/// every other node reads the columns of its input by unqualified reference, the literals of a
/// node from the query are query values, and those of a node from the model are constants.
///
/// # Errors
///
/// A [`GenerateError`] when the input breaks the contract of the stages before E6, such as a
/// node outside the 0.3.0 slice (VS-1) or a `source` without a catalog relation.
pub fn generate_sql(
    plan: &PlanNode,
    catalog: &CatalogSchemaDocument,
    catalog_index: &CatalogIndex,
    model: &InternalModel,
    query: &BoundQuery,
    security: &AdmittedSecurityContext,
) -> Result<GeneratedSql, GenerateError> {
    let environment = Environment {
        catalog: CatalogView::indexed(catalog, catalog_index),
        model,
        security: Some(security),
        time: Some(query.time()),
    };
    let mut writer = StepWriter::pruning(&environment, plan);
    let written = writer.write(plan)?;
    let last = SelectBody {
        items: pass_through(plan, plan.schema())?,
        from: written.name,
        clauses: written.ordering.into_iter().collect(),
    };
    let result_schema = result_schema::result_schema(plan, query)?;
    let filter_bindings = writer.parameters.take_filter_bindings();
    Ok(GeneratedSql {
        sql: statement(&writer.steps, &last),
        parameters: writer.parameters.into_list(),
        result_schema,
        filter_bindings,
    })
}
