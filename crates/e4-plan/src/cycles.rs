//! The cycles of the usable relationship graph: its strongly connected components, so that the
//! datasets of the current chain that a dataset reaches (E4-6.5b, E4-6.5c) are found without a
//! reachability lookup per dataset of the chain.

use std::collections::{BTreeMap, BTreeSet};

use menura_model::internal_model::{GraphEdge, NormalizedName};

/// The datasets of the usable graph that lie on a cycle, each with the identifier of its
/// strongly connected component. A dataset on no cycle reaches no dataset that reaches it.
#[derive(Debug, Default)]
pub(crate) struct Cycles<'model> {
    component: BTreeMap<&'model NormalizedName, usize>,
}

impl<'model> Cycles<'model> {
    /// The cycles of the graph whose edges leaving each dataset are `outgoing`. Linear in the
    /// datasets and edges (Kosaraju, without recursion).
    pub(crate) fn new(outgoing: &BTreeMap<&'model NormalizedName, Vec<&'model GraphEdge>>) -> Self {
        let mut incoming: BTreeMap<&NormalizedName, Vec<&NormalizedName>> = BTreeMap::new();
        for edge in outgoing.values().flatten() {
            incoming.entry(&edge.to).or_default().push(&edge.from);
        }
        let finished = finishing_order(outgoing);
        let mut assigned: BTreeMap<&'model NormalizedName, usize> = BTreeMap::new();
        let mut sizes: Vec<usize> = Vec::new();
        for start in finished.into_iter().rev() {
            if assigned.contains_key(start) {
                continue;
            }
            let id = sizes.len();
            let mut size = 0;
            let mut pending = vec![start];
            assigned.insert(start, id);
            while let Some(current) = pending.pop() {
                size += 1;
                for source in incoming.get(current).into_iter().flatten() {
                    if !assigned.contains_key(source) {
                        assigned.insert(source, id);
                        pending.push(source);
                    }
                }
            }
            sizes.push(size);
        }
        assigned.retain(|_, id| sizes.get(*id).is_some_and(|size| *size > 1));
        Self {
            component: assigned,
        }
    }

    /// Whether `first` and `second` lie on a common cycle: the same strongly connected
    /// component of more than one dataset.
    pub(crate) fn same_cycle(&self, first: &NormalizedName, second: &NormalizedName) -> bool {
        self.component
            .get(first)
            .is_some_and(|component| self.component.get(second) == Some(component))
    }

    /// The datasets of `chain` that `dataset`, its last dataset, reaches, ordered by name: those
    /// of its strongly connected component, `dataset` included when it lies on a cycle (E0E-6).
    /// Empty for a dataset on no cycle, in constant time.
    pub(crate) fn reached_on_chain(
        &self,
        dataset: &NormalizedName,
        chain: &[NormalizedName],
    ) -> Vec<NormalizedName> {
        let Some(component) = self.component.get(dataset) else {
            return Vec::new();
        };
        let reached: BTreeSet<&NormalizedName> = chain
            .iter()
            .filter(|name| self.component.get(name) == Some(component))
            .collect();
        reached.into_iter().cloned().collect()
    }
}

/// Every dataset of `outgoing`, in the order its depth-first walk finishes it; each walk starts
/// at the first dataset by name not yet seen, and visits edges in their order.
fn finishing_order<'model>(
    outgoing: &BTreeMap<&'model NormalizedName, Vec<&'model GraphEdge>>,
) -> Vec<&'model NormalizedName> {
    let mut seen: BTreeSet<&NormalizedName> = BTreeSet::new();
    let mut finished = Vec::new();
    for start in outgoing.keys() {
        if !seen.insert(start) {
            continue;
        }
        let mut pending: Vec<(&NormalizedName, usize)> = vec![(start, 0)];
        while let Some((current, next)) = pending.pop() {
            let edges = outgoing.get(current).map_or(&[][..], Vec::as_slice);
            match edges.get(next) {
                Some(edge) => {
                    pending.push((current, next + 1));
                    if seen.insert(&edge.to) {
                        pending.push((&edge.to, 0));
                    }
                }
                None => finished.push(current),
            }
        }
    }
    finished
}
