//! The catalog column a reference of a `Scan` reads, in the catalog's spelling (PLN-4.5),
//! found through the catalog index built once per handle (R12, R13).

use menura_representations::catalog_index::IndexedRelation;

use super::provenance::CatalogColumn;
use super::scan::unknown;
use crate::compile::InternalError;

/// The column of `relation` named `name`, compared as E0D-1.5 states, in the catalog's
/// spelling (PLN-4.5); the first one of equal normalized names (CAT-8.2 makes them unique).
///
/// # Errors
///
/// An [`InternalError`] when the relation has no such column.
pub(super) fn catalog_column(
    relation: &IndexedRelation<'_>,
    name: &str,
) -> Result<CatalogColumn, InternalError> {
    relation
        .column(name)
        .map(|column| CatalogColumn {
            source: relation.schema().source.clone(),
            column: column.name.clone(),
        })
        .ok_or_else(|| unknown("catalog column", name))
}
