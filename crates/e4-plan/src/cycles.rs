//! The cycles of the usable relationship graph: its strongly connected components, so that the
//! datasets of the current chain that a dataset reaches (E4-6.5b, E4-6.5c) are found without a
//! reachability lookup per dataset of the chain.

use std::collections::{BTreeMap, BTreeSet};

use menura_model::internal_model::{GraphEdge, NormalizedName};

/// The datasets of the usable graph that lie on a cycle, each with the identifier of its
/// strongly connected component. A dataset on no cycle reaches no dataset that reaches it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Cycles {
    component: BTreeMap<NormalizedName, usize>,
}

impl Cycles {
    /// The cycles of the graph whose edges leaving each dataset are `outgoing`. Linear in the
    /// datasets and edges (Kosaraju, without recursion).
    pub(crate) fn new<'model>(
        outgoing: &BTreeMap<&'model NormalizedName, Vec<&'model GraphEdge>>,
    ) -> Self {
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
            let mut size: usize = 0;
            let mut pending = vec![start];
            assigned.insert(start, id);
            while let Some(current) = pending.pop() {
                size = size.saturating_add(1);
                for source in incoming.get(current).into_iter().flatten() {
                    if !assigned.contains_key(source) {
                        assigned.insert(source, id);
                        pending.push(source);
                    }
                }
            }
            sizes.push(size);
        }
        let component = assigned
            .into_iter()
            .filter(|(_, id)| sizes.get(*id).is_some_and(|size| *size > 1))
            .map(|(dataset, id)| (dataset.clone(), id))
            .collect();
        Self { component }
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
                    pending.push((current, next.saturating_add(1)));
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use menura_model::internal_model::{GraphEdge, NormalizedName};

    use super::Cycles;

    fn name(text: &str) -> NormalizedName {
        NormalizedName::new(text)
    }

    fn edge(from: &str, to: &str) -> GraphEdge {
        GraphEdge {
            relationship: name(&format!("{from}_TO_{to}")),
            from: name(from),
            to: name(to),
            one_to_one: false,
        }
    }

    /// `A` ↔ `B` is a cycle; `B` → `C` → `D` leaves it.
    fn edges() -> Vec<GraphEdge> {
        vec![
            edge("A", "B"),
            edge("B", "A"),
            edge("B", "C"),
            edge("C", "D"),
        ]
    }

    fn outgoing(edges: &[GraphEdge]) -> BTreeMap<&NormalizedName, Vec<&GraphEdge>> {
        let mut outgoing: BTreeMap<&NormalizedName, Vec<&GraphEdge>> = BTreeMap::new();
        for edge in edges {
            outgoing.entry(&edge.from).or_default().push(edge);
        }
        outgoing
    }

    #[test]
    fn e4_6_5b_two_datasets_lie_on_a_common_cycle_only_in_one_component() {
        let edges = edges();
        let cycles = Cycles::new(&outgoing(&edges));

        assert!(cycles.same_cycle(&name("A"), &name("B")));
        assert!(!cycles.same_cycle(&name("B"), &name("C")));
        assert!(!cycles.same_cycle(&name("C"), &name("C")));
        assert!(!cycles.same_cycle(&name("C"), &name("D")));
    }

    #[test]
    fn e4_6_5c_the_set_a_holds_the_chain_datasets_of_the_component() {
        let edges = edges();
        let cycles = Cycles::new(&outgoing(&edges));
        let chain = [name("D"), name("B"), name("C"), name("A")];

        assert_eq!(
            cycles.reached_on_chain(&name("A"), &chain),
            vec![name("A"), name("B")]
        );
        assert!(cycles.reached_on_chain(&name("C"), &chain).is_empty());
    }
}
