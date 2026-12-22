//! The catalog schema and the `DuckDB` data script of a generated input set.

use std::fmt::Write as _;

use serde_json::{Value as Json, json};

use crate::properties::input::{Field, FieldKind, InputSet};
use crate::properties::render::SCHEMA;
use crate::properties::render::literal::sql_literal;

/// The catalog schema document: one relation per dataset, its columns in field order.
pub(super) fn catalog_schema(input: &InputSet) -> String {
    let relations: Vec<Json> = input
        .datasets
        .iter()
        .map(|dataset| {
            json!({
                "source": format!("{SCHEMA}.{}", dataset.name),
                "columns": dataset.fields.iter().map(column).collect::<Vec<_>>(),
            })
        })
        .collect();
    let document = json!({
        "contract": "menura.catalog_schema",
        "contract_version": "1.1.0",
        "document_id": {"origin": "properties:generated", "snapshot": "generated"},
        "engine": {"name": "duckdb", "version": "2.0.0"},
        "relations": relations,
    });
    document.to_string()
}

fn column(field: &Field) -> Json {
    let logical_type = match field.kind {
        FieldKind::Integer => json!({"kind": "integer", "bits": 64, "signed": true}),
        FieldKind::Decimal => json!({"kind": "decimal", "precision": 10, "scale": 2}),
        FieldKind::Text => json!({"kind": "text"}),
        FieldKind::Date => json!({"kind": "date"}),
    };
    json!({
        "name": field.name,
        "logical_type": logical_type,
        "physical_type": physical_type(field.kind),
        "nullable": field.nullable,
    })
}

fn physical_type(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Integer => "BIGINT",
        FieldKind::Decimal => "DECIMAL(10, 2)",
        FieldKind::Text => "VARCHAR",
        FieldKind::Date => "DATE",
    }
}

/// The `DuckDB` script that creates schema `generated` and one filled table per dataset.
pub(super) fn data_script(input: &InputSet) -> String {
    let mut script = format!("CREATE SCHEMA {SCHEMA};\n");
    for dataset in &input.datasets {
        let columns: Vec<String> = dataset
            .fields
            .iter()
            .map(|field| {
                let null = if field.nullable { "" } else { " NOT NULL" };
                format!("{} {}{null}", field.name, physical_type(field.kind))
            })
            .collect();
        let _ = writeln!(
            script,
            "CREATE TABLE {SCHEMA}.{} ({});",
            dataset.name,
            columns.join(", ")
        );
        if dataset.rows.is_empty() {
            continue;
        }
        let rows: Vec<String> = dataset
            .rows
            .iter()
            .map(|row| {
                let values: Vec<String> = row.iter().map(sql_literal).collect();
                format!("({})", values.join(", "))
            })
            .collect();
        let _ = writeln!(
            script,
            "INSERT INTO {SCHEMA}.{} VALUES {};",
            dataset.name,
            rows.join(", ")
        );
    }
    script
}
