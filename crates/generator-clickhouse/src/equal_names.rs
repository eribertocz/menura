//! The `clickhouse` dialect declines two equal output names (E6-7.17): `ClickHouse` cannot
//! return two result columns of the same name, and the generator never renames one.

use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::PlanNode;
use menura_representations::origin::Origin;
use menura_representations::result_names::first_repeated_name;

use crate::error::{GenerateError, InvariantViolation};

/// Checks that no two outputs of `query`, generated from `plan`, share a name, compared as E2-5.5 states.
///
/// # Errors
///
/// [`GenerateError::EqualOutputNames`] at the later output of the first equal pair in column
/// order; an internal error, at the final node of `plan`, when that output has no location.
pub(crate) fn check_equal_names(plan: &PlanNode, query: &BoundQuery) -> Result<(), GenerateError> {
    let names = query.result_names();
    let Some((_, later)) = first_repeated_name(&names) else {
        return Ok(());
    };
    let name = names
        .get(later)
        .map(|result| result.name.clone())
        .unwrap_or_default();
    match query.output_location(later) {
        Some(location) => Err(GenerateError::EqualOutputNames {
            origin: Origin::Query(location),
            name,
        }),
        None => Err(GenerateError::new(
            InvariantViolation::ResultColumnMismatch,
            plan.origin(),
        )),
    }
}
