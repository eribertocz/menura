//! What every rewrite reads besides the plan: the query, the model and the catalog.

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;

use crate::evidence::Evidence;

/// The inputs of E5 other than the plan (E5-2), shared by every rewrite.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RewriteContext<'a> {
    /// The bound query the plan answers.
    pub(crate) query: &'a BoundQuery,
    /// The internal model.
    pub(crate) model: &'a InternalModel,
    /// The catalog schema the model was loaded against.
    pub(crate) schema: &'a CatalogSchemaDocument,
    /// The check evidence of the catalog state (CAT-7.3).
    pub(crate) evidence: Evidence<'a>,
}
