//! The SQL of a plan over a hand-built model and its catalog, read through its catalog index.

use menura_generator_clickhouse::{GenerateError, GeneratedSql};
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::catalog_index::CatalogIndex;
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use super::catalog_for;

/// The SQL of `plan` over `model` and its catalog (`catalog_for`).
pub(crate) fn generate_sql(
    plan: &PlanNode,
    model: &InternalModel,
    query: &BoundQuery,
    security: &AdmittedSecurityContext,
) -> Result<GeneratedSql, GenerateError> {
    let catalog = catalog_for(model);
    let index = CatalogIndex::new(&catalog);
    menura_generator_clickhouse::generate_sql(plan, &catalog, &index, model, query, security)
}
