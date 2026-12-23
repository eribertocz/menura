//! The catalog index of R12: relations by `source` and their columns by normalized name.

use menura_contracts::ContractVersion;
use menura_contracts::types::catalog::{
    CatalogSchemaContract, CatalogSchemaDocument, CatalogSchemaMembers, Column, Engine,
    RelationSchema,
};
use menura_contracts::types::common::{LogicalType, Token};

use crate::catalog_index::CatalogIndex;

fn column(name: &str, physical_type: &str) -> Column {
    Column {
        name: name.to_owned(),
        logical_type: LogicalType::Text,
        physical_type: physical_type.to_owned(),
        nullable: true,
    }
}

fn relation(source: &str, columns: Vec<Column>) -> RelationSchema {
    RelationSchema {
        source: source.to_owned(),
        columns,
    }
}

/// `shop.orders` twice (the first one with `Order_Id` twice in two spellings), then
/// `shop.customers`.
fn catalog() -> CatalogSchemaDocument {
    CatalogSchemaMembers {
        contract: CatalogSchemaContract::CatalogSchema,
        contract_version: ContractVersion {
            major: 1,
            minor: 1,
            patch: 0,
        },
        document_id: Token {
            origin: "warehouse:shop".to_owned(),
            snapshot: "schema-1".to_owned(),
        },
        engine: Engine {
            name: "duckdb".to_owned(),
            version: "2.0.0".to_owned(),
        },
        relations: vec![
            relation(
                "shop.orders",
                vec![
                    column("Order_Id", "VARCHAR"),
                    column("AMOUNT", "DECIMAL"),
                    column("ORDER_ID", "INTEGER"),
                ],
            ),
            relation("shop.orders", vec![column("SECOND", "VARCHAR")]),
            relation("shop.customers", vec![column("CUSTOMER_ID", "INTEGER")]),
        ],
    }
    .into()
}

#[test]
fn r12_the_index_finds_a_relation_by_its_source_and_the_first_of_a_repeated_source() {
    let catalog = catalog();
    let index = CatalogIndex::new(&catalog);
    let orders = index.relation(&catalog, "shop.orders").expect("orders");
    assert_eq!(orders.schema(), &catalog.relations[0]);
    let customers = index
        .relation(&catalog, "shop.customers")
        .expect("customers");
    assert_eq!(customers.schema(), &catalog.relations[2]);
}

#[test]
fn r12_the_index_compares_sources_character_for_character() {
    let catalog = catalog();
    let index = CatalogIndex::new(&catalog);
    assert!(index.relation(&catalog, "SHOP.ORDERS").is_none());
    assert!(index.relation(&catalog, "shop.payments").is_none());
}

#[test]
fn r12_the_index_finds_a_column_by_its_normalized_name_the_first_of_equal_names() {
    let catalog = catalog();
    let index = CatalogIndex::new(&catalog);
    let orders = index.relation(&catalog, "shop.orders").expect("orders");
    let found = orders.column("order_id").expect("order_id");
    assert_eq!(found, &catalog.relations[0].columns[0]);
    assert_eq!(
        orders.column("Amount"),
        Some(&catalog.relations[0].columns[1])
    );
    assert!(orders.column("SECOND").is_none());
    let customers = index
        .relation(&catalog, "shop.customers")
        .expect("customers");
    assert_eq!(
        customers.column("customer_id"),
        Some(&catalog.relations[2].columns[0])
    );
}

#[test]
fn r12_an_index_built_from_an_empty_catalog_finds_nothing() {
    let mut catalog = catalog();
    catalog.relations.clear();
    let index = CatalogIndex::new(&catalog);
    assert_eq!(index, CatalogIndex::default());
    assert!(index.relation(&catalog, "shop.orders").is_none());
}
