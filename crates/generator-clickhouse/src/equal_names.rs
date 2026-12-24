//! The `clickhouse` dialect declines two equal output names (E6-7.17): `ClickHouse` cannot
//! return two result columns of the same name, and the generator never renames one.

use menura_representations::bound_query::BoundQuery;
use menura_representations::origin::Origin;

use menura_generator::GenerateError;

/// Checks that no two outputs of `query` share a name, compared as E2-5.5 states.
///
/// # Errors
///
/// [`GenerateError::EqualOutputNames`] at the later output of the first equal pair in column
/// order.
pub(crate) fn check_equal_names(query: &BoundQuery) -> Result<(), GenerateError> {
    match query.repeated_output_name() {
        Some((name, location)) => Err(GenerateError::EqualOutputNames {
            origin: Origin::Query(location),
            name,
        }),
        None => Ok(()),
    }
}
