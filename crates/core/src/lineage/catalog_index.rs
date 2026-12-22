//! The relations of the catalog schema by `source`, and the columns of each by normalized
//! name, built once per lineage walk, so that each `Scan` finds its relation and its columns
//! without scanning the catalog or normalizing every column of its relation (R13).

use std::cell::OnceCell;
use std::collections::BTreeMap;

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::catalog::{CatalogSchemaDocument, RelationSchema};

use super::provenance::CatalogColumn;
use super::scan::unknown;
use crate::compile::InternalError;

/// The relations of a catalog schema by `source`; the first one when two share it.
#[derive(Debug)]
pub(super) struct CatalogIndex<'catalog> {
    relations: BTreeMap<&'catalog str, IndexedRelation<'catalog>>,
}

/// One catalog relation, with its columns by name normalized as E0D-1.5 states, indexed at
/// the first lookup.
#[derive(Debug)]
pub(super) struct IndexedRelation<'catalog> {
    relation: &'catalog RelationSchema,
    columns: OnceCell<BTreeMap<String, &'catalog str>>,
}

impl<'catalog> CatalogIndex<'catalog> {
    /// The index of `catalog`.
    pub(super) fn of(catalog: &'catalog CatalogSchemaDocument) -> Self {
        let mut relations = BTreeMap::new();
        for relation in &catalog.relations {
            relations
                .entry(relation.source.as_str())
                .or_insert_with(|| IndexedRelation {
                    relation,
                    columns: OnceCell::new(),
                });
        }
        Self { relations }
    }

    /// The relation whose `source` is `source`.
    pub(super) fn relation(&self, source: &str) -> Option<&IndexedRelation<'catalog>> {
        self.relations.get(source)
    }
}

impl IndexedRelation<'_> {
    /// The column named `name`, compared as E0D-1.5 states, in the catalog's spelling
    /// (PLN-4.5); the first one of equal normalized names (CAT-8.2 makes them unique).
    ///
    /// # Errors
    ///
    /// An [`InternalError`] when the relation has no such column.
    pub(super) fn column(&self, name: &str) -> Result<CatalogColumn, InternalError> {
        self.columns
            .get_or_init(|| {
                let mut columns = BTreeMap::new();
                for column in &self.relation.columns {
                    columns
                        .entry(normalize_unquoted_identifier(&column.name))
                        .or_insert(column.name.as_str());
                }
                columns
            })
            .get(&normalize_unquoted_identifier(name))
            .map(|column| CatalogColumn {
                source: self.relation.source.clone(),
                column: (*column).to_owned(),
            })
            .ok_or_else(|| unknown("catalog column", name))
    }
}
