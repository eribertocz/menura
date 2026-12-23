//! The relations of the catalog schema by `source`, and the columns of each by normalized
//! name, built once per handle when the model is loaded, so that each `Scan` finds its
//! relation and its columns without scanning the catalog or normalizing every column of its
//! relation (R12, R13).

use std::collections::BTreeMap;

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::catalog::{CatalogSchemaDocument, RelationSchema};

use super::provenance::CatalogColumn;
use super::scan::unknown;
use crate::compile::InternalError;

/// The relations of a catalog schema by `source`, the first one when two share it, each with
/// its columns by name normalized as E0D-1.5 states, the first one of equal names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CatalogIndex {
    relations: BTreeMap<String, RelationColumns>,
}

/// The position of one catalog relation in the catalog schema, and the position of each of
/// its columns by normalized name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RelationColumns {
    position: usize,
    columns: BTreeMap<String, usize>,
}

/// One catalog relation of the catalog schema a [`CatalogIndex`] was built from, with its
/// columns by normalized name.
#[derive(Debug, Clone, Copy)]
pub(super) struct IndexedRelation<'catalog> {
    relation: &'catalog RelationSchema,
    columns: &'catalog BTreeMap<String, usize>,
}

impl CatalogIndex {
    /// The index of `catalog`: linear in its relations and columns, up to the logarithm of an
    /// ordered map.
    pub(crate) fn of(catalog: &CatalogSchemaDocument) -> Self {
        let mut relations = BTreeMap::new();
        for (position, relation) in catalog.relations.iter().enumerate() {
            if !relations.contains_key(relation.source.as_str()) {
                relations.insert(
                    relation.source.clone(),
                    relation_columns(position, relation),
                );
            }
        }
        Self { relations }
    }

    /// The relation of `catalog`, the catalog schema this index was built from, whose `source`
    /// is `source`.
    pub(super) fn relation<'catalog>(
        &'catalog self,
        catalog: &'catalog CatalogSchemaDocument,
        source: &str,
    ) -> Option<IndexedRelation<'catalog>> {
        let indexed = self.relations.get(source)?;
        Some(IndexedRelation {
            relation: catalog.relations.get(indexed.position)?,
            columns: &indexed.columns,
        })
    }
}

/// The columns of `relation`, at `position` in its catalog schema, by normalized name.
fn relation_columns(position: usize, relation: &RelationSchema) -> RelationColumns {
    let mut columns = BTreeMap::new();
    for (column_position, column) in relation.columns.iter().enumerate() {
        columns
            .entry(normalize_unquoted_identifier(&column.name))
            .or_insert(column_position);
    }
    RelationColumns { position, columns }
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
            .get(&normalize_unquoted_identifier(name))
            .and_then(|position| self.relation.columns.get(*position))
            .map(|column| CatalogColumn {
                source: self.relation.source.clone(),
                column: column.name.clone(),
            })
            .ok_or_else(|| unknown("catalog column", name))
    }
}
