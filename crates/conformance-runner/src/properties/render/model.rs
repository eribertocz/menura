//! The model document of a generated input set (Apache Ossie YAML with the Menura
//! extensions: security context declaration, dataset access and row policies).

use std::fmt::Write as _;

use serde_json::{Value as Json, json};

use crate::properties::input::{
    Attribute, Condition, Dataset, FieldKind, InputSet, Metric, Operator, Policy, Relationship,
};
use crate::properties::render::SCHEMA;
use crate::properties::render::literal::sql_literal;

/// The model document of `input`.
pub(super) fn model_document(input: &InputSet) -> String {
    let mut text = String::new();
    text.push_str("version: \"0.1.1\"\nsemantic_model:\n");
    let _ = writeln!(text, "  - name: {SCHEMA}");
    text.push_str("    description: 'An input set generated for the property tests (T9)'\n");
    let declaration = json!({
        "namespace": "menura",
        "version": 1,
        "security_context": {
            "roles": input.roles,
            "attributes": input.attributes.iter().map(attribute_declaration).collect::<Vec<_>>(),
        },
    });
    extension(&mut text, "    ", &declaration);
    text.push_str("    datasets:\n");
    for dataset in &input.datasets {
        dataset_entry(&mut text, dataset, &input.roles);
    }
    if !input.relationships.is_empty() {
        text.push_str("    relationships:\n");
        for relationship in &input.relationships {
            relationship_entry(&mut text, relationship);
        }
    }
    text.push_str("    metrics:\n");
    for metric in &input.metrics {
        metric_entry(&mut text, metric);
    }
    text
}

fn dataset_entry(text: &mut String, dataset: &Dataset, roles: &[String]) {
    let _ = writeln!(text, "      - name: {}", dataset.name);
    let _ = writeln!(text, "        source: {SCHEMA}.{}", dataset.name);
    text.push_str("        primary_key: [id]\n        fields:\n");
    for field in &dataset.fields {
        let _ = writeln!(text, "          - name: {}", field.name);
        let _ = writeln!(
            text,
            "            expression: {{dialects: [{{dialect: ANSI_SQL, expression: '{}'}}]}}",
            field.name
        );
    }
    let mut data = json!({
        "namespace": "menura",
        "version": 1,
        "access": {"mode": "roles", "roles": roles},
    });
    if !dataset.policies.is_empty() {
        data["row_access"] = dataset.policies.iter().map(policy_entry).collect();
    }
    extension(text, "        ", &data);
}

fn relationship_entry(text: &mut String, relationship: &Relationship) {
    let _ = writeln!(text, "      - name: {}", relationship.name);
    let _ = writeln!(text, "        from: {}", relationship.from);
    let _ = writeln!(text, "        to: {}", relationship.to);
    let _ = writeln!(text, "        from_columns: [{}]", relationship.from_field);
    text.push_str("        to_columns: [id]\n");
}

fn metric_entry(text: &mut String, metric: &Metric) {
    let _ = writeln!(text, "      - name: {}", metric.name);
    let _ = writeln!(
        text,
        "        expression: {{dialects: [{{dialect: ANSI_SQL, expression: '{}({}.{})'}}]}}",
        metric.function, metric.dataset, metric.field
    );
}

/// A `custom_extensions` entry of vendor `COMMON` holding `data`, at `indent`.
fn extension(text: &mut String, indent: &str, data: &Json) {
    let quoted = data.to_string().replace('\'', "''");
    let _ = writeln!(text, "{indent}custom_extensions:");
    let _ = writeln!(text, "{indent}  - vendor_name: COMMON");
    let _ = writeln!(text, "{indent}    data: '{quoted}'");
}

fn attribute_declaration(attribute: &Attribute) -> Json {
    let kind = type_name(attribute.kind);
    let written = if attribute.list {
        format!("list<{kind}>")
    } else {
        kind.to_owned()
    };
    json!({"name": attribute.name, "type": written})
}

/// The attribute type of SCY-2.2 for a field kind.
fn type_name(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Integer => "integer",
        FieldKind::Decimal => "decimal(10,2)",
        FieldKind::Text => "text",
        FieldKind::Date => "date",
    }
}

fn policy_entry(policy: &Policy) -> Json {
    let mut entry = json!({"name": policy.name, "condition": condition_text(&policy.condition)});
    if !policy.roles.is_empty() {
        entry["roles"] = json!(policy.roles);
    }
    if !policy.exempt_roles.is_empty() {
        entry["exempt_roles"] = json!(policy.exempt_roles);
    }
    entry
}

/// The text of a condition, in the expression subset.
pub(super) fn condition_text(condition: &Condition) -> String {
    match condition {
        Condition::Literal {
            field,
            operator,
            literal,
        } => format!(
            "{field} {} {}",
            operator_text(*operator),
            sql_literal(literal)
        ),
        Condition::Attribute {
            field,
            operator,
            attribute,
        } => format!(
            "{field} {} USER_ATTRIBUTE('{attribute}')",
            operator_text(*operator)
        ),
        Condition::InList {
            field,
            attribute,
            negated,
        } => {
            let not = if *negated { "NOT " } else { "" };
            format!("{field} {not}IN (USER_ATTRIBUTE('{attribute}'))")
        }
    }
}

/// The SQL text of an operator.
pub(super) fn operator_text(operator: Operator) -> &'static str {
    match operator {
        Operator::Equal => "=",
        Operator::NotEqual => "<>",
        Operator::Less => "<",
        Operator::GreaterOrEqual => ">=",
    }
}
