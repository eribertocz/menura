//! The model hash (E0H-3.2): the CON-2 hash of the whole internal model except source
//! locations and warnings, with each unusable element and its query error codes.

use menura_contracts::{Sha256Hash, canonical_json, hash_bytes};
use menura_model::internal_model::{
    DatasetPair, ModelParts, PathCount, Reachability, RecordedCheck, RelationshipGraph, Summary,
    UnusableElement,
};
use serde_json::Value as Json;

use super::documents::{
    codes, dataset, descriptions, metric, name, names, object, relationship, security_context,
    text, tree,
};

/// The model hash of `parts` (E0H-3.2, MDL-3.1): the hash of the RFC 8785 canonical JSON of
/// its hashed document, written member by member. The reachability of the graph, whose size
/// grows with the square of the number of datasets, is written as canonical text directly,
/// without building its JSON value (R11, R13); the text is the one the value would give.
pub(crate) fn model_hash(parts: &ModelParts) -> Sha256Hash {
    hash_bytes(canonical_document(parts).as_bytes())
}

/// The canonical JSON of the hashed document of `parts`: its members in the order of their
/// names (RFC 8785 §3.2.3), each serialized and dropped before the next is built.
fn canonical_document(parts: &ModelParts) -> String {
    let canonical = |value: Json| canonical_json(&value);
    let members: [(&str, &dyn Fn() -> String); 10] = [
        ("checks", &|| {
            canonical(Json::Array(parts.checks.iter().map(check).collect()))
        }),
        ("datasets", &|| {
            canonical(Json::Array(parts.datasets.iter().map(dataset).collect()))
        }),
        ("descriptions", &|| {
            canonical(descriptions(&parts.descriptions))
        }),
        ("graph", &|| canonical_graph(&parts.graph)),
        ("metrics", &|| {
            canonical(Json::Array(parts.metrics.iter().map(metric).collect()))
        }),
        ("name", &|| canonical(name(&parts.name))),
        ("relationships", &|| {
            canonical(Json::Array(
                parts.relationships.iter().map(relationship).collect(),
            ))
        }),
        ("security_context", &|| {
            canonical(
                parts
                    .security_context
                    .as_ref()
                    .map_or(Json::Null, security_context),
            )
        }),
        ("summaries", &|| {
            canonical(Json::Array(parts.summaries.iter().map(summary).collect()))
        }),
        ("unusable", &|| {
            canonical(Json::Array(parts.unusable.iter().map(unusable).collect()))
        }),
    ];
    let mut document = String::from("{");
    for (position, (member, value)) in members.iter().enumerate() {
        if position > 0 {
            document.push(',');
        }
        document.push_str(&canonical(text(member)));
        document.push(':');
        document.push_str(&value());
    }
    document.push('}');
    document
}

/// The canonical JSON of the hashed form of `graph`: its edges, its reachability and its pairs
/// with several paths.
fn canonical_graph(graph: &RelationshipGraph) -> String {
    let mut text = String::from("{\"edges\":");
    text.push_str(&canonical_json(&edges(graph)));
    text.push_str(",\"reachability\":");
    write_reachability(&graph.reachability, &mut text);
    text.push_str(",\"several_paths\":");
    text.push_str(&canonical_json(&Json::Array(
        graph.several_paths.iter().map(pair).collect(),
    )));
    text.push('}');
    text
}

fn edges(graph: &RelationshipGraph) -> Json {
    Json::Array(
        graph
            .edges
            .iter()
            .map(|edge| {
                object([
                    ("relationship", name(&edge.relationship)),
                    ("from", name(&edge.from)),
                    ("to", name(&edge.to)),
                    ("one_to_one", Json::Bool(edge.one_to_one)),
                ])
            })
            .collect(),
    )
}

/// Writes the canonical JSON of the reachability: for each dataset, ordered by name,
/// `{"dataset": <name>, "reached": [{"dataset": <name>, "paths": "one" | "several"}, …]}`,
/// with the datasets it reaches ordered by name. Each name is serialized once.
fn write_reachability(reachability: &Reachability, text: &mut String) {
    let quoted: Vec<String> = reachability
        .datasets()
        .iter()
        .map(|dataset| canonical_json(&name(dataset)))
        .collect();
    text.push('[');
    for (position, dataset) in reachability.datasets().iter().enumerate() {
        if position > 0 {
            text.push(',');
        }
        text.push_str("{\"dataset\":");
        text.push_str(quoted.get(position).map_or("null", String::as_str));
        text.push_str(",\"reached\":[");
        let reached = reachability
            .index_of(dataset)
            .into_iter()
            .flat_map(|from| reachability.reached(from));
        for (count, (target, paths)) in reached.enumerate() {
            if count > 0 {
                text.push(',');
            }
            text.push_str("{\"dataset\":");
            text.push_str(quoted.get(target.position()).map_or("null", String::as_str));
            text.push_str(match paths {
                PathCount::One => ",\"paths\":\"one\"}",
                PathCount::Several => ",\"paths\":\"several\"}",
            });
        }
        text.push_str("]}");
    }
    text.push(']');
}

fn pair(pair: &DatasetPair) -> Json {
    object([("from", name(&pair.from)), ("to", name(&pair.to))])
}

fn summary(summary: &Summary) -> Json {
    let measures = summary
        .measures
        .iter()
        .map(|measure| {
            object([
                ("field", name(&measure.field)),
                ("base_aggregate", tree(measure.base_aggregate.as_ref())),
            ])
        })
        .collect();
    object([
        ("dataset", name(&summary.dataset)),
        ("of", name(&summary.of)),
        ("measures", Json::Array(measures)),
        ("definition_hash", text(summary.definition_hash.as_str())),
    ])
}

fn check(check: &RecordedCheck) -> Json {
    object([
        ("check_id", text(&check.check_id)),
        ("definition_hash", text(check.definition_hash.as_str())),
    ])
}

fn unusable(element: &UnusableElement) -> Json {
    object([
        ("kind", text(element.kind.as_str())),
        ("name", names(&element.name)),
        ("query_errors", codes(&element.query_errors)),
    ])
}

#[cfg(test)]
mod reference;
