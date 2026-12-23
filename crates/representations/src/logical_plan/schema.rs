//! The output schema of a plan node (E4-3): names, logical types and nullability.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use menura_contracts::types::common::LogicalType;

use crate::names::ColumnName;

/// One column a plan node produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaColumn {
    /// Its name.
    pub name: ColumnName,
    /// Its logical type (CAT-4.1).
    pub logical_type: LogicalType,
    /// Whether it can be NULL.
    pub nullable: bool,
}

/// The columns a plan node produces, in order. Shared, so that a node that keeps the columns
/// of its input, such as a row-policy node, copies none (R13).
#[derive(Debug, Clone)]
pub struct OutputSchema(Arc<Columns>);

/// The columns of a schema, with an index by name built at the first lookup of a wide schema,
/// so that the nodes sharing a wide schema, such as a chain of `SemiJoin` nodes, each find
/// their columns in logarithmic time (R13).
#[derive(Debug)]
struct Columns {
    columns: Box<[SchemaColumn]>,
    by_name: OnceLock<BTreeMap<String, usize>>,
}

/// The widest schema whose columns [`OutputSchema::column`] searches one by one, without an
/// index.
const SEARCHED_WIDTH: usize = 16;

impl OutputSchema {
    /// The schema of `columns`, in order.
    #[must_use]
    pub fn new(columns: Vec<SchemaColumn>) -> Self {
        Self(Arc::new(Columns {
            columns: columns.into_boxed_slice(),
            by_name: OnceLock::new(),
        }))
    }

    /// Whether `other` is this very schema, shared rather than equal: true for a node that keeps
    /// the schema of its input. Constant time.
    #[must_use]
    pub fn is_shared_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The columns, in order.
    #[must_use]
    pub fn columns(&self) -> &[SchemaColumn] {
        &self.0.columns
    }

    /// The first column named `name`, if any. Logarithmic in the width of the schema once it is
    /// indexed.
    ///
    /// ```
    /// use menura_contracts::types::common::LogicalType;
    /// use menura_representations::logical_plan::{OutputSchema, SchemaColumn};
    /// use menura_representations::names::ColumnName;
    ///
    /// let schema = OutputSchema::new(vec![SchemaColumn {
    ///     name: ColumnName::new("REGION"),
    ///     logical_type: LogicalType::Text,
    ///     nullable: true,
    /// }]);
    /// assert!(schema.column("REGION").is_some());
    /// assert!(schema.column("AMOUNT").is_none());
    /// ```
    #[must_use]
    pub fn column(&self, name: &str) -> Option<&SchemaColumn> {
        let columns = &self.0.columns;
        if columns.len() <= SEARCHED_WIDTH {
            return columns.iter().find(|column| column.name.as_str() == name);
        }
        let by_name = self.0.by_name.get_or_init(|| {
            let mut by_name = BTreeMap::new();
            for (position, column) in columns.iter().enumerate() {
                by_name
                    .entry(column.name.as_str().to_owned())
                    .or_insert(position);
            }
            by_name
        });
        by_name
            .get(name)
            .and_then(|position| columns.get(*position))
    }
}

impl PartialEq for OutputSchema {
    fn eq(&self, other: &Self) -> bool {
        self.is_shared_with(other) || self.columns() == other.columns()
    }
}

impl Eq for OutputSchema {}
