//! The relations of the catalog schema by `source`, and the columns of each by normalized
//! name, built the first time a statement reads them, so that each `Scan` finds its relation
//! and its columns without scanning the catalog (R13).

use std::cell::OnceCell;
use std::collections::BTreeMap;

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::catalog::{CatalogSchemaDocument, Column, RelationSchema};

/// The catalog schema, with its relations looked up by `source`.
#[derive(Debug)]
pub(crate) struct CatalogIndex<'input> {
    catalog: &'input CatalogSchemaDocument,
    relations: OnceCell<BTreeMap<&'input str, IndexedRelation<'input>>>,
}

/// One catalog relation, with its columns looked up by normalized name.
#[derive(Debug)]
pub(crate) struct IndexedRelation<'input> {
    relation: &'input RelationSchema,
    columns: OnceCell<BTreeMap<String, &'input Column>>,
}

impl<'input> CatalogIndex<'input> {
    /// The index of `catalog`, built on first use.
    pub(crate) fn new(catalog: &'input CatalogSchemaDocument) -> Self {
        Self {
            catalog,
            relations: OnceCell::new(),
        }
    }

    /// The relation whose `source` is `source`, character for character (CAT-4); the first
    /// one when two share it.
    pub(crate) fn relation(&self, source: &str) -> Option<&IndexedRelation<'input>> {
        self.relations
            .get_or_init(|| {
                let mut relations = BTreeMap::new();
                for relation in &self.catalog.relations {
                    relations
                        .entry(relation.source.as_str())
                        .or_insert_with(|| IndexedRelation {
                            relation,
                            columns: OnceCell::new(),
                        });
                }
                relations
            })
            .get(source)
    }
}

impl<'input> IndexedRelation<'input> {
    /// The column whose name, normalized as E0D-1.1, equals `name` normalized the same way
    /// (CAT-8.2 makes it unique; the first one is kept).
    pub(crate) fn column(&self, name: &str) -> Option<&'input Column> {
        self.columns
            .get_or_init(|| {
                let mut columns = BTreeMap::new();
                for column in &self.relation.columns {
                    columns
                        .entry(normalize_unquoted_identifier(&column.name))
                        .or_insert(column);
                }
                columns
            })
            .get(&normalize_unquoted_identifier(name))
            .copied()
    }
}
