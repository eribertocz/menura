//! Constructors of the parts of `menura.catalog_schema` and `menura.catalog_state`.

use crate::types::catalog::{Column, Engine, RelationSchema};
use crate::types::common::LogicalType;

impl Engine {
    /// Builds an engine from its name and version.
    ///
    /// ```
    /// use menura_contracts::types::catalog::Engine;
    ///
    /// assert_eq!(Engine::new("duckdb", "1.1.0").name, "duckdb");
    /// ```
    #[must_use]
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
        }
    }
}

impl RelationSchema {
    /// Builds a relation from its source and its columns.
    ///
    /// ```
    /// use menura_contracts::types::catalog::RelationSchema;
    ///
    /// assert!(RelationSchema::new("shop.orders", Vec::new()).columns.is_empty());
    /// ```
    #[must_use]
    pub fn new(source: impl Into<String>, columns: Vec<Column>) -> Self {
        Self {
            source: source.into(),
            columns,
        }
    }
}

impl Column {
    /// Builds a column from its name, logical type, physical type and nullability.
    ///
    /// ```
    /// use menura_contracts::types::catalog::Column;
    /// use menura_contracts::types::common::LogicalType;
    ///
    /// let column = Column::new("id", LogicalType::Text, "VARCHAR", false);
    /// assert!(!column.nullable);
    /// ```
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        logical_type: LogicalType,
        physical_type: impl Into<String>,
        nullable: bool,
    ) -> Self {
        Self {
            name: name.into(),
            logical_type,
            physical_type: physical_type.into(),
            nullable,
        }
    }
}
