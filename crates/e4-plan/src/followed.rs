//! The relationships that the visible rows of a dataset follow (E4-6.5, E4-6.5b, E4-6.6): from
//! a dataset, every usable relationship to a dataset that has row policies or reaches one,
//! except a relationship back to a dataset already on the current chain. The usable graph is
//! indexed once per plan.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use menura_model::internal_model::{GraphEdge, InternalModel, NormalizedName};

use crate::cycles::Cycles;

/// The usable relationship graph, indexed by dataset, with the datasets that have row
/// policies or reach one.
#[derive(Debug)]
pub(crate) struct PolicyGraph<'model> {
    /// The relationships that leave each dataset, ordered by relationship name.
    outgoing: BTreeMap<&'model NormalizedName, Vec<&'model GraphEdge>>,
    /// The relationships that reach each dataset, ordered by relationship name.
    arriving: OnceCell<BTreeMap<&'model NormalizedName, Vec<&'model GraphEdge>>>,
    /// The datasets that lie on a cycle, by strongly connected component.
    cycles: OnceCell<Cycles<'model>>,
    /// The model, whose relationships `arriving` indexes when a plan first reads it.
    model: &'model InternalModel,
    /// The datasets that have row policies or reach, along usable relationships, a dataset
    /// that has some.
    governed: BTreeSet<&'model NormalizedName>,
}

impl<'model> PolicyGraph<'model> {
    /// The index of the usable graph of `model`.
    pub(crate) fn new(model: &'model InternalModel) -> Self {
        let mut outgoing: BTreeMap<&NormalizedName, Vec<&GraphEdge>> = BTreeMap::new();
        let mut incoming: BTreeMap<&NormalizedName, Vec<&NormalizedName>> = BTreeMap::new();
        for edge in &model.parts().graph.edges {
            outgoing.entry(&edge.from).or_default().push(edge);
            incoming.entry(&edge.to).or_default().push(&edge.from);
        }
        for edges in outgoing.values_mut() {
            edges.sort_by(|left, right| left.relationship.cmp(&right.relationship));
        }
        let mut governed: BTreeSet<&NormalizedName> = model
            .parts()
            .datasets
            .iter()
            .filter(|dataset| !dataset.row_policies.is_empty())
            .map(|dataset| &dataset.name)
            .collect();
        let mut pending: VecDeque<&NormalizedName> = governed.iter().copied().collect();
        while let Some(current) = pending.pop_front() {
            for source in incoming.get(current).into_iter().flatten() {
                if governed.insert(source) {
                    pending.push_back(source);
                }
            }
        }
        Self {
            outgoing,
            arriving: OnceCell::new(),
            cycles: OnceCell::new(),
            model,
            governed,
        }
    }

    /// The datasets that lie on a cycle, found when a plan first asks: most plans follow no
    /// relationship of a cycle and never do.
    fn cycles(&self) -> &Cycles<'model> {
        self.cycles.get_or_init(|| Cycles::new(&self.outgoing))
    }

    /// The relationships that reach `dataset`, ordered by relationship name: those along which
    /// a `SemiJoin` can read its visible rows (E4-6.5c).
    pub(crate) fn arriving(
        &self,
        dataset: &NormalizedName,
    ) -> impl Iterator<Item = &'model GraphEdge> {
        self.arriving
            .get_or_init(|| arriving_edges(self.model))
            .get(dataset)
            .into_iter()
            .flatten()
            .copied()
    }

    /// The set A of E4-6.5c for `dataset`, the last dataset of `chain`: the datasets of `chain`
    /// it reaches, ordered by name. Empty, in constant time, for a dataset on no cycle.
    pub(crate) fn reached_on_chain(
        &self,
        dataset: &NormalizedName,
        chain: &[NormalizedName],
    ) -> Vec<NormalizedName> {
        self.cycles().reached_on_chain(dataset, chain)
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
        let mut stepped = if self.cycles().same_cycle(dataset, next) {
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
            .filter(|edge| !chain.contains(&edge.to) && self.governed.contains(&edge.to))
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
        let mut pending = VecDeque::from([(home, 0)]);
        while let Some((current, distance)) = pending.pop_front() {
            found.push((current, distance));
            for edge in self.leaving(current) {
                if seen.insert(&edge.to) {
                    pending.push_back((&edge.to, distance + 1));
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
        walk.towards(std::slice::from_ref(home)).unwrap_or_default()
    }

    fn leaving(&self, dataset: &NormalizedName) -> impl Iterator<Item = &'model GraphEdge> {
        self.outgoing.get(dataset).into_iter().flatten().copied()
    }
}

/// The pair (D, A) of E4-6.5c: a dataset and the datasets of the current chain it reaches.
type ChainKey = (NormalizedName, Vec<NormalizedName>);

/// A walk of [`PolicyGraph::temporal_towards`] that remembers what each pair (D, A) leads to.
struct TemporalWalk<'walk, 'model> {
    graph: &'walk PolicyGraph<'model>,
    target: &'walk NormalizedName,
    model: &'walk InternalModel,
    /// For each pair walked, the temporal relationships on the chains from it that reach
    /// `target`, or `None` when none does.
    known: BTreeMap<ChainKey, Option<BTreeSet<&'model NormalizedName>>>,
}

impl<'model> TemporalWalk<'_, 'model> {
    /// The temporal relationships followed from the last dataset of `chain` on the chains that
    /// reach `target`; `None` when no chain from it reaches `target`.
    fn towards(&mut self, chain: &[NormalizedName]) -> Option<BTreeSet<&'model NormalizedName>> {
        let current = chain.last()?;
        let key = (current.clone(), self.graph.reached_on_chain(current, chain));
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        let mut found: Option<BTreeSet<&'model NormalizedName>> = None;
        for edge in self.graph.followed(current, chain) {
            let mut next_chain = chain.to_vec();
            next_chain.push(edge.to.clone());
            let further = if &edge.to == self.target {
                Some(BTreeSet::new())
            } else {
                self.towards(&next_chain)
            };
            let Some(further) = further else {
                continue;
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
        self.known.insert(key, found.clone());
        found
    }
}

/// The relationships of `model` that reach each dataset, ordered by relationship name.
fn arriving_edges(model: &InternalModel) -> BTreeMap<&NormalizedName, Vec<&GraphEdge>> {
    let mut arriving: BTreeMap<&NormalizedName, Vec<&GraphEdge>> = BTreeMap::new();
    for edge in &model.parts().graph.edges {
        arriving.entry(&edge.to).or_default().push(edge);
    }
    for edges in arriving.values_mut() {
        edges.sort_by(|left, right| left.relationship.cmp(&right.relationship));
    }
    arriving
}
