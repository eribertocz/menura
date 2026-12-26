//! Admission of the catalog schema and catalog state documents, in the order of checks of
//! CAT-9.1: JSON, then `contract` and `contract_version`, then the JSON Schema, then, for the
//! state document, `schema_document_id`, then the CAT-8 rules.

mod period;
mod schema_rules;
mod state_rules;

use std::hash::Hash;

use crate::admission::{AdmissionCode, AdmissionError, IncomingContract, decode};
use crate::hashing::HashSet;
use crate::types::catalog::{
    CatalogSchemaContract, CatalogSchemaDocument, CatalogStateContract, CatalogStateDocument,
};

/// Admits a catalog schema document (CAT-3, CAT-8, CAT-9).
///
/// # Errors
///
/// The first failure, in the order of CAT-9.1: `ECAT-01` when the text is not JSON, `ECAT-02`
/// when `contract` or `contract_version` is not supported, `ECAT-01` when the document does not
/// satisfy its JSON Schema, and `ECAT-03` when it violates a CAT-8 rule. Each error makes `load`
/// fail.
///
/// # Example
///
/// ```
/// use menura_contracts::{AdmissionCode, admit_catalog_schema};
///
/// let error = admit_catalog_schema("{}").unwrap_err();
/// assert_eq!(error.code, AdmissionCode::Ecat02);
/// ```
pub fn admit_catalog_schema(text: &str) -> Result<CatalogSchemaDocument, AdmissionError> {
    let contract = IncomingContract::CatalogSchema;
    let document = contract.parse_json(text)?;
    contract.check_contract(&document)?;
    contract.validate(&document)?;
    let schema: CatalogSchemaDocument = decode(contract, &document)?;
    schema_rules::check(&schema)
        .map_err(|violation| violation.into_error(contract, AdmissionCode::Ecat03))?;
    Ok(schema)
}

/// Admits a catalog state document against `schema`, the admitted schema document in use
/// (CAT-2.2, CAT-3, CAT-8, CAT-9).
///
/// `schema_document_id` is checked before the CAT-8 rules, so the rules that need a schema
/// (CAT-8.4, CAT-8.5) are always checked against the schema the state refers to.
/// CAT-8.8 needs the model's summaries and is checked by the caller.
///
/// # Errors
///
/// The first failure, in the order of CAT-9.1: `WCAT-01` when the text is not JSON, `WCAT-02`
/// when `contract` or `contract_version` is not supported, `WCAT-01` when the document does not
/// satisfy its JSON Schema, `WCAT-04` when its `schema_document_id` is not the `document_id` of
/// `schema`, and `WCAT-03` when it violates a CAT-8 rule. Every code is a warning
/// ([`AdmissionCode::is_warning`]): the state document is then ignored.
pub fn admit_catalog_state(
    text: &str,
    schema: &CatalogSchemaDocument,
) -> Result<CatalogStateDocument, AdmissionError> {
    let contract = IncomingContract::CatalogState;
    let document = contract.parse_json(text)?;
    contract.check_contract(&document)?;
    contract.validate(&document)?;
    let state: CatalogStateDocument = decode(contract, &document)?;
    if state.schema_document_id != schema.document_id {
        return Err(contract.error(
            AdmissionCode::Wcat04,
            "/schema_document_id",
            format!(
                "the state is consistent with schema document `{}` / `{}`, but the schema in \
                 use is `{}` / `{}`",
                state.schema_document_id.origin,
                state.schema_document_id.snapshot,
                schema.document_id.origin,
                schema.document_id.snapshot
            ),
        ));
    }
    state_rules::check(&state, schema)
        .map_err(|violation| violation.into_error(contract, AdmissionCode::Wcat03))?;
    Ok(state)
}

/// The `WCAT-05` warning of an admitted catalog schema that uses the former contract name
/// `semantic_compiler.catalog_schema`, located at `/contract` (CON-0.5); `None` for the name
/// `menura.catalog_schema`. The schema stays admitted.
///
/// # Example
///
/// ```
/// use menura_contracts::{admit_catalog_schema, schema_former_name_warning};
///
/// let text = r#"{"contract": "semantic_compiler.catalog_schema", "contract_version": "1.0.0",
///     "document_id": {"origin": "o", "snapshot": "1"},
///     "engine": {"name": "duckdb", "version": "1"}, "relations": []}"#;
/// let schema = admit_catalog_schema(text).unwrap();
/// assert_eq!(schema_former_name_warning(&schema).unwrap().code.as_str(), "WCAT-05");
/// ```
#[must_use]
pub fn schema_former_name_warning(schema: &CatalogSchemaDocument) -> Option<AdmissionError> {
    (schema.contract == CatalogSchemaContract::FormerCatalogSchema)
        .then(|| former_name_warning(IncomingContract::CatalogSchema))
}

/// The `WCAT-05` warning of an admitted catalog state that uses the former contract name
/// `semantic_compiler.catalog_state`, located at `/contract` (CON-0.5); `None` for the name
/// `menura.catalog_state`. The state stays admitted.
#[must_use]
pub fn state_former_name_warning(state: &CatalogStateDocument) -> Option<AdmissionError> {
    (state.contract == CatalogStateContract::FormerCatalogState)
        .then(|| former_name_warning(IncomingContract::CatalogState))
}

fn former_name_warning(contract: IncomingContract) -> AdmissionError {
    let kind = contract.kind();
    contract.error(
        AdmissionCode::Wcat05,
        "/contract",
        format!(
            "`{}` is the former contract name; it is read as `{kind}` until 1.0.0, so write \
             `{kind}` instead",
            kind.former_contract_name()
        ),
    )
}

/// The first violation of a CAT-8 rule.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RuleViolation {
    /// JSON Pointer (RFC 6901) of the offending value.
    pointer: String,
    /// English description naming the offending item.
    message: String,
}

impl RuleViolation {
    fn new(pointer: String, message: String) -> Self {
        Self { pointer, message }
    }

    fn into_error(self, contract: IncomingContract, code: AdmissionCode) -> AdmissionError {
        contract.error(code, &self.pointer, self.message)
    }
}

/// The first item whose key equals the key of an earlier one, with its index.
fn first_repeated<'item, Item, Key: Eq + Hash>(
    items: &'item [Item],
    key: impl Fn(&'item Item) -> Key,
) -> Option<(usize, &'item Item)> {
    let mut seen = HashSet::default();
    items
        .iter()
        .enumerate()
        .find(|(_, item)| !seen.insert(key(item)))
}
