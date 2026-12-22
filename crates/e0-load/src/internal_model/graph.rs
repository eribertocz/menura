//! The relationships and the graph of the usable ones (E0H-2 "Graph", E0H-2.3).
//!
//! The graph keeps the nodes of E0.e and drops every edge an element made unusable after E0.e
//! (`E0F-05`, E0-4.2a); reachability and the multiple-path pairs are then recomputed over the
//! remaining edges with the E0.e algorithm.

use menura_model::internal_model::{
    DatasetPair, GraphEdge, NormalizedName, PathCount, Reachability, Relationship,
    RelationshipGraph, TemporalJoin,
};

use super::assembly::Assembly;
use super::datasets::by_name;
use super::located::{declared, location_of, normalized, written};
use crate::cardinality::Cardinality;
use crate::outline::RelationshipOutline;
use crate::relationships::paths::reachability;
use crate::relationships::{self, PathCount as Paths, Reachable};

/// The relationship `outline`, usable or not. A `OneToMany` relationship is recorded with its
/// sides and their columns exchanged, so that `from` is its many side (OSS-5.3); a `OneToOne`
/// relationship is recorded as written, and its graph has an edge in each direction.
pub(super) fn relationship(
    assembly: &Assembly<'_, '_>,
    outline: &RelationshipOutline<'_>,
) -> Relationship {
    let names = |columns: &[crate::outline::DeclaredName<'_>]| {
        columns
            .iter()
            .map(|column| normalized(&column.name))
            .collect()
    };
    let (from, to, from_columns, to_columns) = if outline.cardinality == Cardinality::OneToMany {
        (
            &outline.to,
            &outline.from,
            &outline.to_columns,
            &outline.from_columns,
        )
    } else {
        (
            &outline.from,
            &outline.to,
            &outline.from_columns,
            &outline.to_columns,
        )
    };
    Relationship {
        name: declared(outline.name.as_ref()),
        from: declared(from.as_ref()),
        to: declared(to.as_ref()),
        from_columns: names(from_columns),
        to_columns: names(to_columns),
        temporal: assembly
            .input
            .extensions
            .temporal_declaration(&outline.pointer)
            .map(|declaration| TemporalJoin {
                from_time: written(&declaration.from_time),
                population: written(&declaration.population),
            }),
        descriptions: assembly.descriptions(&outline.pointer),
        query_errors: assembly.usability.codes(&outline.pointer),
        location: location_of(assembly.document, &outline.pointer),
    }
}

/// The graph of the relationships that are still usable (E0H-2.3). Reachability is
/// recomputed with the E0.e algorithm only when an edge was dropped after E0.e; otherwise the
/// graph is the E0.e graph and its reachability is reused.
pub(super) fn graph(assembly: &Assembly<'_, '_>) -> RelationshipGraph {
    let analyzed = &assembly.input.relationships;
    let remaining = remaining_graph(assembly);
    let recomputed;
    let (reachable, several_paths) = if remaining.edges.len() == analyzed.graph.edges.len() {
        (&analyzed.reachable, &analyzed.several_paths)
    } else {
        recomputed = reachability(&remaining);
        (&recomputed.0, &recomputed.1)
    };
    let names: Vec<NormalizedName> = remaining
        .datasets
        .iter()
        .map(|dataset| normalized(&dataset.name))
        .collect();
    let node = |index: usize| -> NormalizedName {
        names.get(index).cloned().unwrap_or_else(|| declared(None))
    };
    let edges = remaining.edges.iter().map(|edge| GraphEdge {
        relationship: normalized(&edge.name),
        from: node(edge.from.0),
        to: node(edge.to.0),
        one_to_one: edge.one_to_one,
    });
    let mut pairs: Vec<DatasetPair> = several_paths
        .iter()
        .map(|pair| DatasetPair {
            from: node(pair.from.0),
            to: node(pair.to.0),
        })
        .collect();
    pairs.sort();
    RelationshipGraph {
        edges: by_name(edges, |edge| &edge.relationship),
        reachability: by_name_reachability(names, reachable),
        several_paths: pairs,
    }
}

/// The reachability of the graph whose datasets, in graph order, are `names`, with `reachable`
/// by graph order, as a [`Reachability`] over the datasets ordered by name.
fn by_name_reachability(names: Vec<NormalizedName>, reachable: &[Vec<Reachable>]) -> Reachability {
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by(|left, right| names.get(*left).cmp(&names.get(*right)));
    let mut rank = vec![0; names.len()];
    for (position, index) in order.iter().enumerate() {
        if let Some(slot) = rank.get_mut(*index) {
            *slot = position;
        }
    }
    let reached: Vec<Vec<(usize, PathCount)>> = order
        .iter()
        .map(|index| {
            reachable
                .get(*index)
                .into_iter()
                .flatten()
                .filter_map(|target| {
                    let paths = match target.paths {
                        Paths::One => PathCount::One,
                        Paths::Several => PathCount::Several,
                    };
                    rank.get(target.dataset.0)
                        .map(|position| (*position, paths))
                })
                .collect()
        })
        .collect();
    let mut sorted = names;
    sorted.sort();
    Reachability::new(sorted, &reached)
}

/// The E0.e graph without the edges made unusable after E0.e.
fn remaining_graph(assembly: &Assembly<'_, '_>) -> relationships::RelationshipGraph {
    let analyzed = &assembly.input.relationships.graph;
    relationships::RelationshipGraph {
        datasets: analyzed.datasets.clone(),
        edges: analyzed
            .edges
            .iter()
            .filter(|edge| assembly.usability.is_usable(&edge.pointer))
            .cloned()
            .collect(),
    }
}
