//! The documents of a generated input set: the model (YAML), the catalog schema, the `DuckDB`
//! script that creates and fills its tables, the security context and the query envelope.
//! Every document is a pure function of the input set, so a seed yields byte-identical
//! documents on every platform (T9).

mod catalog;
mod literal;
mod model;
mod requests;

pub use literal::{date_text, decimal_text, sql_literal};

use crate::properties::input::InputSet;

/// The schema of every generated relation, also the model name used by the SQL form.
pub const SCHEMA: &str = "generated";

/// The documents of one input set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Documents {
    /// The model document (`model.yaml`).
    pub model: String,
    /// The catalog schema document.
    pub catalog_schema: String,
    /// The `DuckDB` script creating and filling the tables (`data.sql`).
    pub data_sql: String,
    /// The security context document.
    pub security_context: String,
    /// The query envelope.
    pub query: String,
}

/// Renders every document of `input`.
#[must_use]
pub fn render(input: &InputSet) -> Documents {
    Documents {
        model: model::model_document(input),
        catalog_schema: catalog::catalog_schema(input),
        data_sql: catalog::data_script(input),
        security_context: requests::security_context(&input.context),
        query: requests::query(&input.query),
    }
}

impl Documents {
    /// Every document in a fixed order, each with its file name.
    #[must_use]
    pub fn files(&self) -> [(&'static str, &str); 5] {
        [
            ("model.yaml", &self.model),
            ("catalog-schema.json", &self.catalog_schema),
            ("data.sql", &self.data_sql),
            ("security-context.json", &self.security_context),
            ("query.json", &self.query),
        ]
    }
}
