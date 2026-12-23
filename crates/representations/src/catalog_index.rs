//! The relations of an admitted catalog schema by `source`, and the columns of each by
//! normalized name (CAT-4, E0D-1.1). Built once per loaded model, so that the lineage of
//! `core` and each dialect generator find a relation and its columns without scanning the
//! catalog on every compilation (R12, R13).

use std::collections::BTreeMap;

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::catalog::{CatalogSchemaDocument, Column, RelationSchema};

/// The relations of a catalog schema by `source`, the first one when two share it, each with
/// its columns by name normalized as E0D-1.1 states, the first one of equal names (CAT-8.2
/// makes them unique). It holds positions, not the schema: read it with the catalog schema it
/// was built from.
///
/// ```
/// use menura_contracts::types::catalog::CatalogSchemaDocument;
/// use menura_representations::catalog_index::CatalogIndex;
/// # fn read(catalog: &CatalogSchemaDocument) {
/// let index = CatalogIndex::new(catalog);
/// if let Some(relation) = index.relation(catalog, "sales.orders") {
///     let _ = relation.column("order_id");
/// }
/// # }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogIndex {
    relations: BTreeMap<String, RelationColumns>,
}

/// The position of one relation in its catalog schema, and the position of each of its columns
/// by normalized name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RelationColumns {
    position: usize,
    columns: BTreeMap<String, usize>,
}

/// One relation of the catalog schema a [`CatalogIndex`] was built from, with its columns by
/// normalized name.
#[derive(Debug, Clone, Copy)]
pub struct IndexedRelation<'catalog> {
    relation: &'catalog RelationSchema,
    columns: &'catalog BTreeMap<String, usize>,
}

impl CatalogIndex {
    /// The index of `catalog`: linear in its relations and columns, up to the logarithm of an
    /// ordered map.
    #[must_use]
    pub fn new(catalog: &CatalogSchemaDocument) -> Self {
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
    /// is `source`, character for character (CAT-4); `None` when it has none.
    #[must_use]
    pub fn relation<'catalog>(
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

impl<'catalog> IndexedRelation<'catalog> {
    /// The relation.
    #[must_use]
    pub fn schema(&self) -> &'catalog RelationSchema {
        self.relation
    }

    /// The column whose name, normalized as E0D-1.1, equals `name` normalized the same way;
    /// `None` when the relation has none.
    #[must_use]
    pub fn column(&self, name: &str) -> Option<&'catalog Column> {
        self.columns
            .get(&normalize_unquoted_identifier(name))
            .and_then(|position| self.relation.columns.get(*position))
    }
}
