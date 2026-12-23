//! The documents are `#[non_exhaustive]`, so that a minor version can add a member (CON-6.6);
//! outside the crate they are built from their members.

use menura_contracts::types::catalog::{
    CatalogSchemaDocument, CatalogSchemaMembers, CatalogStateDocument, CatalogStateMembers,
};

const CATALOG_SCHEMA: &str =
    include_str!("../../../spec/contracts/examples/catalog-schema.example.json");
const CATALOG_STATE: &str =
    include_str!("../../../spec/contracts/examples/catalog-state.example.json");

#[test]
fn con_6_6_a_catalog_state_built_from_its_members_is_the_document() {
    let document: CatalogStateDocument = serde_json::from_str(CATALOG_STATE).unwrap();
    let built = CatalogStateDocument::from(CatalogStateMembers {
        contract: document.contract,
        contract_version: document.contract_version,
        document_id: document.document_id.clone(),
        schema_document_id: document.schema_document_id.clone(),
        relations: document.relations.clone(),
        checks: document.checks.clone(),
    });
    assert_eq!(built, document);
}

#[test]
fn con_6_6_a_catalog_schema_built_from_its_members_is_the_document() {
    let document: CatalogSchemaDocument = serde_json::from_str(CATALOG_SCHEMA).unwrap();
    let built = CatalogSchemaDocument::from(CatalogSchemaMembers {
        contract: document.contract,
        contract_version: document.contract_version,
        document_id: document.document_id.clone(),
        engine: document.engine.clone(),
        relations: document.relations.clone(),
    });
    assert_eq!(built, document);
}
