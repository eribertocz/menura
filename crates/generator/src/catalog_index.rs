//! The catalog schema a statement reads, with its relations by `source` and the columns of
//! each by normalized name, so that each `Scan` finds its relation and its columns without
//! scanning the catalog (R13). A query reads the index built once per loaded model (R12).

use std::borrow::Cow;

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_representations::catalog_index::{CatalogIndex, IndexedRelation};

/// The admitted catalog schema and its index.
#[derive(Debug)]
pub(crate) struct CatalogView<'input> {
    catalog: &'input CatalogSchemaDocument,
    index: Cow<'input, CatalogIndex>,
}

impl<'input> CatalogView<'input> {
    /// `catalog` read through `index`, the index built from it once per loaded model.
    pub(crate) fn indexed(
        catalog: &'input CatalogSchemaDocument,
        index: &'input CatalogIndex,
    ) -> Self {
        Self {
            catalog,
            index: Cow::Borrowed(index),
        }
    }

    /// `catalog` with an index of its own, for a statement that is not a query, such as an
    /// integrity check, which runs once per loaded model.
    pub(crate) fn new(catalog: &'input CatalogSchemaDocument) -> Self {
        Self {
            catalog,
            index: Cow::Owned(CatalogIndex::new(catalog)),
        }
    }

    /// The relation whose `source` is `source`, character for character (CAT-4); the first
    /// one when two share it.
    pub(crate) fn relation(&self, source: &str) -> Option<IndexedRelation<'_>> {
        self.index.relation(self.catalog, source)
    }
}
