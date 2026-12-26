//! The relationships that the visible rows of a dataset follow (E4-6.5, E4-6.5b, E4-6.6): from
//! a dataset, every usable relationship to a dataset that has row policies or reaches one,
//! except a relationship back to a dataset already on the current chain. The usable graph is
//! indexed once per model ([`PolicyIndex`]), so a plan reads only the datasets it visits
//! (R12, R13).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use menura_model::internal_model::{GraphEdge, InternalModel, NormalizedName};

use crate::cycles::Cycles;

/// The usable relationship graph of a model, indexed by dataset, with the datasets that have
/// row policies or reach one, and the cycles. Built once per model, as part of the
/// [`crate::PlanIndex`]; every plan over that model reads it through a [`PolicyGraph`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PolicyIndex {
    /// The positions in the graph of the edges that leave each dataset, ordered by
    /// relationship name, then by graph order.
    outgoing: BTreeMap<NormalizedName, Vec<usize>>,
    /// The positions in the graph of the edges that reach each dataset, in the same order.
    arriving: BTreeMap<NormalizedName, Vec<usize>>,
    /// The datasets that lie on a cycle, by strongly connected component.
    cycles: Cycles,
    /// The datasets that have row policies or reach, along usable relationships, a dataset
    /// that has some.
    governed: BTreeSet<NormalizedName>,
}

impl PolicyIndex {
    /// The index of the usable graph of `model`: linear in its datasets and edges, up to the
    /// logarithm of an ordered map.
    pub(crate) fn new(model: &InternalModel) -> Self {
        let edges = &model.parts().graph.edges;
        let outgoing = positions_by(edges, |edge| &edge.from);
        let arriving = positions_by(edges, |edge| &edge.to);
        let leaving: BTreeMap<&NormalizedName, Vec<&GraphEdge>> = outgoing
            .iter()
            .map(|(dataset, positions)| (dataset, edges_at(edges, positions).collect()))
            .collect();
        Self {
            cycles: Cycles::new(&leaving),
            governed: governed(model, &arriving),
            outgoing,
            arriving,
        }
    }
}

/// The positions of `edges`, grouped by the dataset `end` gives, each group ordered by
/// relationship name, then by graph order.
fn positions_by(
    edges: &[GraphEdge],
    end: impl Fn(&GraphEdge) -> &NormalizedName,
) -> BTreeMap<NormalizedName, Vec<usize>> {
    let mut grouped: BTreeMap<NormalizedName, Vec<usize>> = BTreeMap::new();
    for (position, edge) in edges.iter().enumerate() {
        match grouped.get_mut(end(edge)) {
            Some(positions) => positions.push(position),
            None => {
                grouped.insert(end(edge).clone(), vec![position]);
            }
        }
    }
    for positions in grouped.values_mut() {
        positions.sort_by(|left, right| {
            let name = |position: &usize| edges.get(*position).map(|edge| &edge.relationship);
            name(left).cmp(&name(right))
        });
    }
    grouped
}

/// The edges of `edges` at `positions`, in that order.
fn edges_at<'model>(
    edges: &'model [GraphEdge],
    positions: &[usize],
) -> impl Iterator<Item = &'model GraphEdge> {
    positions.iter().filter_map(|position| edges.get(*position))
}

/// The datasets of `model` that have row policies, and every dataset that reaches one along
/// the edges whose positions `arriving` gives by the dataset they reach.
fn governed(
    model: &InternalModel,
    arriving: &BTreeMap<NormalizedName, Vec<usize>>,
) -> BTreeSet<NormalizedName> {
    let edges = &model.parts().graph.edges;
    let mut governed: BTreeSet<NormalizedName> = model
        .parts()
        .datasets
        .iter()
        .filter(|dataset| !dataset.row_policies.is_empty())
        .map(|dataset| dataset.name.clone())
        .collect();
    let mut pending: VecDeque<NormalizedName> = governed.iter().cloned().collect();
    while let Some(current) = pending.pop_front() {
        let positions = arriving.get(&current).map_or(&[][..], Vec::as_slice);
        for edge in edges_at(edges, positions) {
            if governed.insert(edge.from.clone()) {
                pending.push_back(edge.from.clone());
            }
        }
    }
    governed
}

/// The usable relationship graph of a model as a plan reads it: the edges of the model and
/// their [`PolicyIndex`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct PolicyGraph<'model> {
    /// The edges of the model's relationship graph.
    edges: &'model [GraphEdge],
    /// Their index, built from the same model.
    index: &'model PolicyIndex,
}

impl<'model> PolicyGraph<'model> {
    /// The usable graph of `model`, read through `index`, the index of `model`.
    pub(crate) fn new(model: &'model InternalModel, index: &'model PolicyIndex) -> Self {
        Self {
            edges: &model.parts().graph.edges,
            index,
        }
    }

    /// The relationships that reach `dataset`, ordered by relationship name: those along which
    /// a `SemiJoin` can read its visible rows (E4-6.5c).
    pub(crate) fn arriving(
        &self,
        dataset: &NormalizedName,
    ) -> impl Iterator<Item = &'model GraphEdge> + use<'model> {
        let positions = self
            .index
            .arriving
            .get(dataset)
            .map_or(&[][..], Vec::as_slice);
        edges_at(self.edges, positions)
    }

    /// The set A of E4-6.5c for `dataset`, the last dataset of `chain`: the datasets of `chain`
    /// it reaches, ordered by name. Empty, in constant time, for a dataset on no cycle.
    pub(crate) fn reached_on_chain(
        &self,
        dataset: &NormalizedName,
        chain: &[NormalizedName],
    ) -> Vec<NormalizedName> {
        self.index.cycles.reached_on_chain(dataset, chain)
    }

    /// The chain of E4-6.5b after `chain`, whose last dataset is `dataset`, steps on to
    /// `next`, kept to the datasets that can still matter: those on a cycle with `next`. Only
    /// they can be reached again from `next` ([`Self::followed`]) or be in its pair (D, A)
    /// ([`Self::reached_on_chain`]): a dataset of the chain on no cycle with `next` cannot be
    /// reached from it. So the chain never grows past one cycle, and following a long path
    /// copies no long chain.
    pub(crate) fn stepped_chain(
        &self,
        chain: &[NormalizedName],
        dataset: &NormalizedName,
        next: &NormalizedName,
    ) -> Vec<NormalizedName> {
        let mut stepped = if self.index.cycles.same_cycle(dataset, next) {
            chain.to_vec()
        } else {
            Vec::new()
        };
        stepped.push(next.clone());
        stepped
    }

    /// The relationships E4-6.5 follows from `dataset`, the last dataset of `chain`, ordered
    /// by relationship name. Each one is followed separately, even when several reach the same
    /// dataset (E4-6.6).
    pub(crate) fn followed(
        &self,
        dataset: &NormalizedName,
        chain: &[NormalizedName],
    ) -> Vec<&'model GraphEdge> {
        self.leaving(dataset)
            .filter(|edge| !chain.contains(&edge.to) && self.index.governed.contains(&edge.to))
            .collect()
    }

    /// The length of the shortest path from `home` to every dataset it reaches, `home`
    /// included at 0.
    pub(crate) fn distances(
        &self,
        home: &'model NormalizedName,
    ) -> Vec<(&'model NormalizedName, usize)> {
        let mut seen: BTreeSet<&NormalizedName> = BTreeSet::from([home]);
        let mut found = Vec::new();
        let mut pending = VecDeque::from([(home, 0_usize)]);
        while let Some((current, distance)) = pending.pop_front() {
            found.push((current, distance));
            for edge in self.leaving(current) {
                if seen.insert(&edge.to) {
                    pending.push_back((&edge.to, distance.saturating_add(1)));
                }
            }
        }
        found
    }

    /// The temporal relationships that the visible rows of `home` follow on their way to
    /// `target` (E4-6.5, VAL-2.17), as `followed` walks them from `home`, ordered by name. Each
    /// pair (D, A) of E4-6.5c is walked once, so the walk is linear in the visible-row nodes of
    /// `home`, never in the number of chains (R13).
    pub(crate) fn temporal_towards(
        &self,
        home: &'model NormalizedName,
        target: &NormalizedName,
        model: &InternalModel,
    ) -> BTreeSet<&'model NormalizedName> {
        let mut walk = TemporalWalk {
            graph: self,
            target,
            model,
            known: BTreeMap::new(),
        };
        walk.towards(home).unwrap_or_default()
    }

    fn leaving(
        &self,
        dataset: &NormalizedName,
    ) -> impl Iterator<Item = &'model GraphEdge> + use<'model> {
        let positions = self
            .index
            .outgoing
            .get(dataset)
            .map_or(&[][..], Vec::as_slice);
        edges_at(self.edges, positions)
    }
}

/// The pair (D, A) of E4-6.5c: a dataset and the datasets of the current chain it reaches.
type ChainKey = (NormalizedName, Vec<NormalizedName>);

/// A walk of [`PolicyGraph::temporal_towards`] that remembers what each pair (D, A) leads to.
/// It keeps the chains it is walking on an explicit stack, not by recursion, so the depth of
/// the plan never exhausts the thread stack (R13).
struct TemporalWalk<'walk, 'model> {
    graph: &'walk PolicyGraph<'model>,
    target: &'walk NormalizedName,
    model: &'walk InternalModel,
    /// For each pair walked, the temporal relationships on the chains from it that reach
    /// `target`, or `None` when none does.
    known: BTreeMap<ChainKey, Option<BTreeSet<&'model NormalizedName>>>,
}

/// One chain of a [`TemporalWalk`] while its relationships are walked.
struct WalkedChain<'model> {
    /// The chain, from the home dataset.
    chain: Vec<NormalizedName>,
    /// The pair (D, A) of its last dataset.
    key: ChainKey,
    /// The relationships followed from its last dataset that are still to walk.
    edges: std::vec::IntoIter<&'model GraphEdge>,
    /// The temporal relationships found so far on the chains from it that reach the target;
    /// `None` while none does.
    found: Option<BTreeSet<&'model NormalizedName>>,
}

impl<'model> TemporalWalk<'_, 'model> {
    /// The temporal relationships followed from `home` on the chains that reach `target`;
    /// `None` when no chain from it reaches `target`.
    fn towards(&mut self, home: &NormalizedName) -> Option<BTreeSet<&'model NormalizedName>> {
        let chain = vec![home.clone()];
        let key = self.key(home, &chain);
        let mut current = self.walked(chain, key);
        let mut waiting: Vec<(WalkedChain<'model>, &'model GraphEdge)> = Vec::new();
        loop {
            if let Some(edge) = current.edges.next() {
                if &edge.to == self.target {
                    self.absorb(&mut current.found, Some(BTreeSet::new()), edge);
                    continue;
                }
                let mut next_chain = current.chain.clone();
                next_chain.push(edge.to.clone());
                let key = self.key(&edge.to, &next_chain);
                if let Some(known) = self.known.get(&key).cloned() {
                    self.absorb(&mut current.found, known, edge);
                } else {
                    let next = self.walked(next_chain, key);
                    waiting.push((current, edge));
                    current = next;
                }
                continue;
            }
            self.known.insert(current.key, current.found.clone());
            let Some((mut reader, edge)) = waiting.pop() else {
                return current.found;
            };
            self.absorb(&mut reader.found, current.found, edge);
            current = reader;
        }
    }

    /// The pair (D, A) of `dataset`, the last dataset of `chain`.
    fn key(&self, dataset: &NormalizedName, chain: &[NormalizedName]) -> ChainKey {
        (dataset.clone(), self.graph.reached_on_chain(dataset, chain))
    }

    /// The start of the walk of `chain`, whose pair (D, A) is `key`.
    fn walked(&self, chain: Vec<NormalizedName>, key: ChainKey) -> WalkedChain<'model> {
        let edges = self.graph.followed(&key.0, &chain).into_iter();
        WalkedChain {
            chain,
            key,
            edges,
            found: None,
        }
    }

    /// Adds to `found` what the chains along `edge` lead to, `further`, and `edge` itself when
    /// it is temporal; nothing when no chain along `edge` reaches the target.
    fn absorb(
        &self,
        found: &mut Option<BTreeSet<&'model NormalizedName>>,
        further: Option<BTreeSet<&'model NormalizedName>>,
        edge: &'model GraphEdge,
    ) {
        let Some(further) = further else {
            return;
        };
        let reached = found.get_or_insert_with(BTreeSet::new);
        reached.extend(further);
        let is_temporal = self
            .model
            .relationship(&edge.relationship)
            .is_some_and(|relationship| relationship.temporal.is_some());
        if is_temporal {
            reached.insert(&edge.relationship);
        }
    }
}
