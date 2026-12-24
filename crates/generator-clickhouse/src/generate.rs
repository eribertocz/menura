//! The entry points of the `ClickHouse` generator: each calls the dialect-neutral generator with
//! [`ClickHouse`].

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_generator::{
    CheckInputs, GenerateError, GeneratedCheckSql, GeneratedSql, PeriodicCheck, QueryInputs,
    SnapshotCheck, TemporalOrphansCheck, ValidityCheck,
};
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::catalog_index::CatalogIndex;
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use crate::dialect::ClickHouse;

/// Generates the `ClickHouse` SQL of `plan`, the optimized plan of `query`, over `model` and its
/// admitted `catalog` schema, read through `catalog_index` ([`CatalogIndex::new`] of `catalog`,
/// built once per loaded model), for the user of `security` (E6-4).
///
/// # Errors
///
/// What [`menura_generator::generate_sql`] reports for `ClickHouse`.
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
    menura_generator::generate_sql(&ClickHouse, plan, inputs)
}

/// Generates the `ClickHouse` SQL of the integrity-check `plan` over `model` and its admitted
/// `catalog` schema (CHK-4.2).
///
/// # Errors
///
/// What [`menura_generator::generate_check_sql`] reports for `ClickHouse`.
pub fn generate_check_sql(
    plan: &PlanNode,
    catalog: &CatalogSchemaDocument,
    model: &InternalModel,
) -> Result<GeneratedCheckSql, GenerateError> {
    menura_generator::generate_check_sql(&ClickHouse, plan, catalog, model)
}

/// Generates the `ClickHouse` SQL of the `population` check with `mode: validity` (CHK-6.3).
///
/// # Errors
///
/// What [`menura_generator::generate_validity_check_sql`] reports for `ClickHouse`.
pub fn generate_validity_check_sql(
    check: &ValidityCheck<'_>,
    inputs: CheckInputs<'_>,
) -> Result<GeneratedCheckSql, GenerateError> {
    menura_generator::generate_validity_check_sql(&ClickHouse, check, inputs)
}

/// Generates the `ClickHouse` SQL of the `population` check with `mode: periodic` (CHK-6.4).
///
/// # Errors
///
/// What [`menura_generator::generate_periodic_check_sql`] reports for `ClickHouse`.
pub fn generate_periodic_check_sql(
    check: &PeriodicCheck<'_>,
    inputs: CheckInputs<'_>,
) -> Result<GeneratedCheckSql, GenerateError> {
    menura_generator::generate_periodic_check_sql(&ClickHouse, check, inputs)
}

/// Generates the `ClickHouse` SQL of the `semi_additive` check (CHK-6.5, ADD-6).
///
/// # Errors
///
/// What [`menura_generator::generate_snapshot_check_sql`] reports for `ClickHouse`.
pub fn generate_snapshot_check_sql(
    check: &SnapshotCheck<'_>,
    inputs: CheckInputs<'_>,
) -> Result<GeneratedCheckSql, GenerateError> {
    menura_generator::generate_snapshot_check_sql(&ClickHouse, check, inputs)
}

/// Generates the `ClickHouse` SQL of the `temporal_orphans` check of a temporal relationship
/// (VAL-2.16a).
///
/// # Errors
///
/// What [`menura_generator::generate_temporal_orphans_check_sql`] reports for `ClickHouse`.
pub fn generate_temporal_orphans_check_sql(
    check: &TemporalOrphansCheck<'_>,
    inputs: CheckInputs<'_>,
) -> Result<GeneratedCheckSql, GenerateError> {
    menura_generator::generate_temporal_orphans_check_sql(&ClickHouse, check, inputs)
}
