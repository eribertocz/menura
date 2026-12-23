//! The security context and the query envelope of a generated input set.

use serde_json::{Map, Value as Json, json};

use crate::properties::input::{AttributeValue, Query, SecurityContext, Value};
use crate::properties::render::SCHEMA;
use crate::properties::render::literal::{date_text, decimal_text, sql_literal};
use crate::properties::render::model::operator_text;

/// The security context document: integers as numbers, decimals and dates as strings
/// (SCY-2.2).
pub(super) fn security_context(context: &SecurityContext) -> String {
    let attributes: Map<String, Json> = context
        .attributes
        .iter()
        .map(|(name, value)| {
            let written = match value {
                AttributeValue::Scalar(scalar) => attribute_value(scalar),
                AttributeValue::List(items) => {
                    Json::Array(items.iter().map(attribute_value).collect())
                }
            };
            (name.clone(), written)
        })
        .collect();
    json!({
        "contract": "menura.security_context",
        "contract_version": "1.1.0",
        "subject": "generated",
        "roles": context.roles,
        "attributes": attributes,
    })
    .to_string()
}

fn attribute_value(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Integer(number) => json!(number),
        Value::Decimal(hundredths) => json!(decimal_text(*hundredths)),
        Value::Text(text) => json!(text),
        Value::Date(day) => json!(date_text(*day)),
    }
}

/// The query envelope, in the form of `query`.
pub(super) fn query(query: &Query) -> String {
    let mut envelope = json!({
        "contract": "menura.query",
        "contract_version": "1.1.0",
        "time_zone": "UTC",
    });
    match query {
        Query::Semantic {
            dimensions,
            metrics,
            filter,
        } => {
            let mut body = Map::new();
            if !dimensions.is_empty() {
                body.insert("dimensions".to_owned(), json!(dimensions));
            }
            if !metrics.is_empty() {
                let entries: Vec<Json> = metrics
                    .iter()
                    .map(|metric| json!({"metric": metric, "alias": metric}))
                    .collect();
                body.insert("metrics".to_owned(), Json::Array(entries));
            }
            if let Some(filter) = filter {
                let text = format!(
                    "{} {} {}",
                    filter.dimension,
                    operator_text(filter.operator),
                    sql_literal(&filter.literal)
                );
                body.insert("filter".to_owned(), json!(text));
            }
            envelope["query"] = Json::Object(body);
        }
        Query::Sql {
            dataset,
            group_by,
            metrics,
        } => envelope["sql"] = json!(sql_text(dataset, group_by, metrics)),
    }
    envelope.to_string()
}

/// `SELECT t.<group_by>, AGG(t.<metric>) AS <metric> FROM generated.<dataset> AS t GROUP BY
/// t.<group_by>`.
fn sql_text(dataset: &str, group_by: &[String], metrics: &[String]) -> String {
    let grouped: Vec<String> = group_by.iter().map(|field| format!("t.{field}")).collect();
    let mut selected = grouped.clone();
    selected.extend(
        metrics
            .iter()
            .map(|metric| format!("AGG(t.{metric}) AS {metric}")),
    );
    let mut text = format!(
        "SELECT {} FROM {SCHEMA}.{dataset} AS t",
        selected.join(", ")
    );
    if !grouped.is_empty() {
        text.push_str(" GROUP BY ");
        text.push_str(&grouped.join(", "));
    }
    text
}
