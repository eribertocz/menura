//! `E0H-01`: a dataset D is unusable when, in the declared relationship graph, some unusable
//! relationship X → Y has X equal to D or reachable from D, and Y equal to or reaching a
//! dataset with `row_access`, even if other routes stay usable: E4-6.5 follows every route, so
//! losing one would drop a row policy (E0-4.2a, E0H-2.3). It is computed by reachability: one
//! backward pass from the datasets with `row_access`, then one backward pass from the sources
//! of those unusable relationships, taken by normalized name. A dataset whose row policy reads
//! an unusable field is unusable too, with every dataset that reaches it, by one backward pass
//! from each such dataset, taken by the normalized name of the policy.

use std::collections::VecDeque;

use menura_model::internal_model::{NormalizedName, RowAccessCause, RowAccessCut};

use super::ModelInput;
use super::index::ModelIndex;
use super::located::declared;
use crate::cardinality::Cardinality;
use crate::hashing::HashMap;
use crate::outline::{DeclaredName, ModelOutline};
use crate::pointer::JsonPointer;

/// The query error code of a dataset whose row policies cannot all be propagated (E0H-5).
pub(super) const UNREACHABLE_ROW_ACCESS: &str = "E0H-01";

/// One declared relationship between two declared datasets, by dataset position.
struct DeclaredEdge<'model> {
    pointer: &'model JsonPointer,
    name: NormalizedName,
    from: usize,
    to: usize,
}

/// The declared relationship graph of a model, before any relationship is made unusable,
/// indexed once.
pub(super) struct DeclaredGraph<'model> {
    datasets: Vec<(&'model JsonPointer, NormalizedName)>,
    edges: Vec<DeclaredEdge<'model>>,
    /// The datasets each dataset is reached from in one step.
    incoming: Vec<Vec<usize>>,
    /// Whether each dataset has row policies or reaches a dataset that has some.
    leads_to_row_access: Vec<bool>,
}

impl<'model> DeclaredGraph<'model> {
    /// The declared graph of `model`, with the datasets that have row policies in `input`.
    pub(super) fn new(input: &'model ModelInput<'_, '_>, model: &'model ModelOutline<'_>) -> Self {
        let datasets: Vec<(&JsonPointer, NormalizedName)> = model
            .datasets
            .iter()
            .map(|dataset| (&dataset.pointer, declared(dataset.name.as_ref())))
            .collect();
        let position: HashMap<&JsonPointer, usize> = datasets
            .iter()
            .enumerate()
            .map(|(index, (pointer, _))| (*pointer, index))
            .collect();
        let index = ModelIndex::new(model);
        let dataset_at = |name: Option<&DeclaredName<'_>>| {
            name.and_then(|name| index.dataset(&name.name))
                .and_then(|dataset| position.get(&dataset.pointer).copied())
        };
        let mut edges: Vec<DeclaredEdge<'model>> = Vec::new();
        for relationship in &model.relationships {
            let (Some(from), Some(to)) = (
                dataset_at(relationship.from.as_ref()),
                dataset_at(relationship.to.as_ref()),
            ) else {
                continue;
            };
            for (from, to) in step_directions(relationship.cardinality, from, to) {
                edges.push(DeclaredEdge {
                    pointer: &relationship.pointer,
                    name: declared(relationship.name.as_ref()),
                    from,
                    to,
                });
            }
        }
        edges.sort_by(|left, right| left.name.cmp(&right.name));
        let mut incoming: Vec<Vec<usize>> = datasets.iter().map(|_| Vec::new()).collect();
        for edge in &edges {
            if let Some(sources) = incoming.get_mut(edge.to) {
                sources.push(edge.from);
            }
        }
        let pointers: Vec<&JsonPointer> = datasets.iter().map(|(pointer, _)| *pointer).collect();
        let leads_to_row_access = backwards_reach(&row_access_of(input, &pointers), &incoming);
        Self {
            datasets,
            edges,
            incoming,
            leads_to_row_access,
        }
    }

    /// Every dataset that reaches a relationship `is_usable` rejects whose target is or
    /// reaches a dataset with `row_access`, with the first such relationship by normalized
    /// name, in document order.
    pub(super) fn cut_off(
        &self,
        is_usable: impl Fn(&JsonPointer) -> bool,
    ) -> Vec<(&'model JsonPointer, RowAccessCut)> {
        let mut cut: Vec<Option<&NormalizedName>> = vec![None; self.datasets.len()];
        let cutting = self.edges.iter().filter(|edge| {
            !is_usable(edge.pointer)
                && self
                    .leads_to_row_access
                    .get(edge.to)
                    .copied()
                    .unwrap_or(false)
        });
        for edge in cutting {
            self.claim_reaching(&mut cut, edge.from, &edge.name);
        }
        self.datasets
            .iter()
            .zip(cut)
            .filter_map(|((pointer, dataset), relationship)| {
                Some((
                    *pointer,
                    RowAccessCut {
                        dataset: dataset.clone(),
                        cause: RowAccessCause::Relationship(relationship?.clone()),
                    },
                ))
            })
            .collect()
    }
    /// Every dataset that is or reaches the dataset of one of `policies` (E0-4.2a), with the
    /// first such policy by normalized name and the dataset of that policy, in document order.
    pub(super) fn reaching_policies(
        &self,
        policies: &[(&JsonPointer, NormalizedName)],
    ) -> Vec<(&'model JsonPointer, RowAccessCut)> {
        let position: HashMap<&JsonPointer, usize> = self
            .datasets
            .iter()
            .enumerate()
            .map(|(index, (pointer, _))| (*pointer, index))
            .collect();
        let mut ordered: Vec<(usize, &NormalizedName)> = policies
            .iter()
            .filter_map(|(dataset, policy)| position.get(dataset).map(|index| (*index, policy)))
            .collect();
        ordered.sort_by(|left, right| left.1.cmp(right.1));
        let mut cut: Vec<Option<(usize, &NormalizedName)>> = vec![None; self.datasets.len()];
        for (origin, policy) in ordered {
            self.claim_reaching(&mut cut, origin, (origin, policy));
        }
        self.datasets
            .iter()
            .zip(cut)
            .filter_map(|((pointer, _), claim)| {
                let (origin, policy) = claim?;
                let (_, dataset) = self.datasets.get(origin)?;
                Some((
                    *pointer,
                    RowAccessCut {
                        dataset: dataset.clone(),
                        cause: RowAccessCause::Policy(policy.clone()),
                    },
                ))
            })
            .collect()
    }

    /// Gives `claim` to the dataset at `start` and to every dataset that reaches it, except
    /// those already claimed, whose own reaching datasets an earlier claim already took.
    fn claim_reaching<Claim: Copy>(
        &self,
        claims: &mut [Option<Claim>],
        start: usize,
        claim: Claim,
    ) {
        let mut pending = VecDeque::from([start]);
        while let Some(current) = pending.pop_front() {
            let Some(slot) = claims.get_mut(current) else {
                continue;
            };
            if slot.is_some() {
                continue;
            }
            *slot = Some(claim);
            pending.extend(self.incoming.get(current).into_iter().flatten().copied());
        }
    }
}

/// The edges of a relationship written from the dataset at `from` to the dataset at `to`, each
/// as the dataset it leaves and the dataset it reaches, in the direction of its steps (OSS-5.3):
/// as written for `ManyToOne`, exchanged for `OneToMany`, and both ways for `OneToOne`, as
/// E0.e reads it.
fn step_directions(cardinality: Cardinality, from: usize, to: usize) -> Vec<(usize, usize)> {
    match cardinality {
        Cardinality::ManyToOne => vec![(from, to)],
        Cardinality::OneToMany => vec![(to, from)],
        Cardinality::OneToOne => vec![(from, to), (to, from)],
    }
}

/// Whether each of `datasets` has row policies in `input`.
fn row_access_of(input: &ModelInput<'_, '_>, datasets: &[&JsonPointer]) -> Vec<bool> {
    datasets
        .iter()
        .map(|pointer| {
            input
                .extensions
                .security
                .policies
                .iter()
                .any(|policy| &policy.dataset == *pointer)
        })
        .collect()
}

/// Which datasets reach, in zero or more steps, a dataset marked in `targets`, given the
/// datasets each one is `incoming` from.
fn backwards_reach(targets: &[bool], incoming: &[Vec<usize>]) -> Vec<bool> {
    let mut reached = targets.to_vec();
    let mut pending: VecDeque<usize> = targets
        .iter()
        .enumerate()
        .filter(|(_, target)| **target)
        .map(|(index, _)| index)
        .collect();
    while let Some(current) = pending.pop_front() {
        for source in incoming.get(current).into_iter().flatten() {
            if let Some(mark) = reached.get_mut(*source)
                && !*mark
            {
                *mark = true;
                pending.push_back(*source);
            }
        }
    }
    reached
}
