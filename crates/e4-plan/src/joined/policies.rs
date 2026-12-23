//! The row-policy checks of a query with a join (SQJ-5.7, E4-6.9, E4-6.9b).

use menura_model::internal_model::{Dataset, InternalModel};
use menura_representations::bound_query::BoundJoins;
use menura_representations::paths::Branches;
use menura_security::AdmittedSecurityContext;

use super::explanation::policy_roots;
use crate::error::PlanError;
use crate::followed::{PolicyGraph, PolicyIndex};
use crate::policy_visits::{RowFilters, row_filters_from};

/// The row filters every `Scan` of the query reads its visible rows with, checked in the order
/// of SQJ-5.7: branches in branch order; within a branch, the measured instance's dataset (the
/// first relation's for the key branch), then every other relation of `FROM` in text order, each
/// with the datasets whose policies take part in its visible rows, in the order of E4-6.9; each
/// dataset once per query.
///
/// # Errors
///
/// [`PlanError::MissingAttribute`] (`ESEC-02`) for the first applicable policy in that order
/// that needs an absent attribute; then [`PlanError::MissingReferenceTime`] (`EQRY-03`); an
/// internal error for an input the stages before E4 never produce.
pub(crate) fn check_joined_policies(
    branches: &Branches,
    joins: &BoundJoins,
    model: &InternalModel,
    policies: &PolicyIndex,
    security: &AdmittedSecurityContext,
    has_reference_time: bool,
) -> Result<RowFilters, PlanError> {
    let roots: Vec<&Dataset> = policy_roots(branches, joins, model)?;
    let graph = PolicyGraph::new(model, policies);
    row_filters_from(&roots, model, &graph, security, has_reference_time)
}
