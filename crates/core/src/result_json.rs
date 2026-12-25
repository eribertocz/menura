//! The output document of a compile or describe result, written as its JSON text: the mapping
//! every wrapper needs, matched here, in the crate that defines the results, so that a variant
//! added in a minor version (CON-6.6a) is written by every wrapper without a change to it.

use crate::compile::CompileResult;
use crate::describe::DescribeResult;
use crate::json::{OutputError, description_json, document_json, plan_json};

impl CompileResult {
    /// Whether the result is a compile error: the CLI exits `1` and an MCP tool result is an
    /// error (ARC-5.4, ARC-6.1).
    ///
    /// ```
    /// use menura_core::{CompileOptions, LoadOptions, compile, load};
    /// # let model = include_bytes!("../tests/fixtures/shop/model.yaml");
    /// # let catalog_schema = include_bytes!("../tests/fixtures/shop/catalog-schema.json");
    ///
    /// let handle = load(model, catalog_schema, None, &LoadOptions::default()).unwrap();
    /// let compilation = compile(&handle, b"{}", b"{}", &CompileOptions::default());
    /// assert!(compilation.result.is_error());
    /// ```
    #[must_use]
    pub fn is_error(&self) -> bool {
        match self {
            Self::Plan(_) => false,
            Self::Error(_) => true,
        }
    }

    /// The JSON text of the result: the compiled plan as [`plan_json`] writes it, or the compile
    /// error as [`document_json`] writes it.
    ///
    /// # Errors
    ///
    /// An [`OutputError`] when the document cannot be serialized.
    pub fn json(&self) -> Result<String, OutputError> {
        match self {
            Self::Plan(plan) => plan_json(plan),
            Self::Error(error) => document_json(error),
        }
    }
}

impl DescribeResult {
    /// Whether the result is a compile error: the CLI exits `1` and an MCP tool result is an
    /// error (ARC-5.4, ARC-6.1).
    #[must_use]
    pub fn is_error(&self) -> bool {
        match self {
            Self::Description(_) => false,
            Self::Error(_) => true,
        }
    }

    /// The JSON text of the result: the model description as [`description_json`] writes it,
    /// or the compile error as [`document_json`] writes it.
    ///
    /// # Errors
    ///
    /// An [`OutputError`] when the document cannot be serialized.
    pub fn json(&self) -> Result<String, OutputError> {
        match self {
            Self::Description(document) => description_json(document),
            Self::Error(error) => document_json(error),
        }
    }
}
