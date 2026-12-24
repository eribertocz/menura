//! The entry points of the `DuckDB` generator: each calls the dialect-neutral generator with
//! [`DuckDb`].

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_generator::{GenerateError, GeneratedCheckSql, GeneratedSql, QueryInputs};
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::catalog_index::CatalogIndex;
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use crate::dialect::DuckDb;

/// Generates the `DuckDB` SQL of `plan`, the optimized plan of `query`, over `model` and its
/// admitted `catalog` schema, read through `catalog_index` ([`CatalogIndex::new`] of `catalog`,
/// built once per loaded model), for the user of `security` (E6-4).
///
/// # Errors
///
/// What [`menura_generator::generate_sql`] reports for `DuckDB`.
pub fn generate_sql(
    plan: &PlanNode,
    catalog: &CatalogSchemaDocument,
    catalog_index: &CatalogIndex,
    model: &InternalModel,
    query: &BoundQuery,
    security: &AdmittedSecurityContext,
) -> Result<GeneratedSql, GenerateError> {
    let inputs = QueryInputs {
        catalog,
        catalog_index,
        model,
        query,
        security,
    };
    menura_generator::generate_sql(&DuckDb, plan, inputs)
}

/// Generates the `DuckDB` SQL of the integrity-check `plan` over `model` and its admitted
/// `catalog` schema (CHK-4.2).
///
/// # Errors
///
/// What [`menura_generator::generate_check_sql`] reports for `DuckDB`.
pub fn generate_check_sql(
    plan: &PlanNode,
    catalog: &CatalogSchemaDocument,
    model: &InternalModel,
) -> Result<GeneratedCheckSql, GenerateError> {
    menura_generator::generate_check_sql(&DuckDb, plan, catalog, model)
}
