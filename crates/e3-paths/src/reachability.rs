//! Reachability over the authorized subgraph through many-to-one steps (E3-3.1, E2-4.8).

use std::collections::BTreeSet;

use menura_model::internal_model::{NormalizedName, Reachability, RelationshipGraph};
use menura_representations::bound_query::AuthorizedSubgraph;

/// The many-to-one steps the query may take: the edges of the relationship graph whose
/// relationship is authorized (E2-4.8), read through the subgraph's index of the edges leaving
/// each dataset, only when a search asks (R12). The graph has no self-relationship (E0E-3.5).
#[derive(Debug)]
pub(crate) struct AuthorizedGraph<'model> {
    graph: &'model RelationshipGraph,
    subgraph: AuthorizedSubgraph,
    /// What each dataset reaches in the whole graph (E0E-6): a dataset that does not reach
    /// another there does not reach it in the authorized subgraph either.
    reachability: &'model Reachability,
}

impl<'model> AuthorizedGraph<'model> {
    /// The edges of `graph` that `subgraph`, built over `graph`, authorizes.
    pub(crate) fn new(graph: &'model RelationshipGraph, subgraph: &AuthorizedSubgraph) -> Self {
        Self {
            graph,
            subgraph: subgraph.clone(),
            reachability: &graph.reachability,
        }
    }

    /// Whether a path leads from `from` to `to`. The path from a dataset to itself is empty,
    /// so a dataset always reaches itself (E3-3.1). The search visits only datasets from which
    /// `to` is reachable in the whole graph (R13).
    pub(crate) fn reaches(&self, from: &NormalizedName, to: &NormalizedName) -> bool {
        if from == to {
            return true;
        }
        if !model_reaches(self.reachability, from, to) {
            return false;
        }
        let mut visited: BTreeSet<&NormalizedName> = BTreeSet::from([from]);
        let mut pending: Vec<&NormalizedName> = vec![from];
        while let Some(dataset) = pending.pop() {
            for edge in self.subgraph.leaving(self.graph, dataset) {
                let reached = &edge.to;
                if reached == to {
                    return true;
                }
                if model_reaches(self.reachability, reached, to) && visited.insert(reached) {
                    pending.push(reached);
                }
            }
        }
        false
    }

    /// Whether every dataset of `homes` reaches `to`: the reach of a metric whose components'
    /// home datasets are `homes` (E3-3.4).
    pub(crate) fn all_reach(&self, homes: &[&NormalizedName], to: &NormalizedName) -> bool {
        homes.iter().all(|home| self.reaches(home, to))
    }
}

/// Whether `to`, a dataset other than `from`, is reachable from `from` in the whole graph of
/// usable relationships (E0E-6), in constant time once both are found by name.
pub(crate) fn model_reaches(
    reachability: &Reachability,
    from: &NormalizedName,
    to: &NormalizedName,
) -> bool {
    match (reachability.index_of(from), reachability.index_of(to)) {
        (Some(from), Some(to)) => reachability.paths(from, to).is_some(),
        _ => false,
    }
}
