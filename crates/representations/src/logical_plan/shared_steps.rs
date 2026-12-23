//! The steps that several branches of a SQL-form query share (SQJ-5.1): its scans, joins and
//! `WHERE` filter are equal nodes in every branch, read by each, which E6 emits once
//! (E6-4.12). The pruning of E6-4.14 gives such equal nodes the columns that all their readers
//! read, so that one step serves every branch.

use std::collections::{BTreeMap, BTreeSet};

use super::{Operation, PlanNode};

/// For each node of a SQL-form join subplan, the address of the first equal node: the class
/// that equal nodes share. A node it does not list is its own class.
#[derive(Debug, Clone, Default)]
pub(super) struct SharedSteps(BTreeMap<usize, usize>);

impl SharedSteps {
    /// The classes of the nodes of the plan rooted at `plan` that hold a `RelationJoin` or lie
    /// under one that does. A plan with no `RelationJoin` has none, and costs one walk.
    pub(super) fn of(plan: &PlanNode) -> Self {
        let holding = holding_relation_joins(plan);
        let mut representatives: Vec<&PlanNode> = Vec::new();
        let mut classes = BTreeMap::new();
        let mut seen: BTreeSet<(usize, bool)> = BTreeSet::new();
        let mut pending = vec![(plan, false)];
        while let Some((node, inside)) = pending.pop() {
            if !seen.insert((address(node), inside)) {
                continue;
            }
            let shared = inside || holding.contains(&address(node));
            if shared && !classes.contains_key(&address(node)) {
                let representative =
                    if let Some(known) = representatives.iter().find(|known| **known == node) {
                        address(known)
                    } else {
                        representatives.push(node);
                        address(node)
                    };
                classes.insert(address(node), representative);
            }
            pending.extend(node.inputs().into_iter().map(|input| (input, shared)));
        }
        Self(classes)
    }

    /// The class of `node`: the address of the first node equal to it in a SQL-form join
    /// subplan, else its own address.
    pub(super) fn class(&self, node: &PlanNode) -> usize {
        let own = address(node);
        self.0.get(&own).copied().unwrap_or(own)
    }
}

/// The addresses of the nodes of the plan rooted at `plan` that are or read a `RelationJoin`,
/// each node decided once, after its inputs.
fn holding_relation_joins(plan: &PlanNode) -> BTreeSet<usize> {
    let mut decided: BTreeMap<usize, bool> = BTreeMap::new();
    let mut pending = vec![(plan, false)];
    while let Some((node, inputs_decided)) = pending.pop() {
        if decided.contains_key(&address(node)) {
            continue;
        }
        let inputs = node.inputs();
        if inputs_decided {
            let holds = matches!(node.operation(), Operation::RelationJoin { .. })
                || inputs
                    .iter()
                    .any(|input| decided.get(&address(input)) == Some(&true));
            decided.insert(address(node), holds);
        } else {
            pending.push((node, true));
            pending.extend(inputs.into_iter().map(|input| (input, false)));
        }
    }
    decided
        .into_iter()
        .filter_map(|(node, holds)| holds.then_some(node))
        .collect()
}

fn address(node: &PlanNode) -> usize {
    std::ptr::from_ref(node).addr()
}
