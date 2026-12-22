//! The policy chains of a plan (E5-6.1): each `Scan` outside a row-policy node, with the
//! row-policy nodes directly above it, `RowPolicy` first and then each `SemiJoin` (E4-4.0b).

use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{Operation, PlanNode};

/// One `Scan` of a plan, outside a row-policy node, with its policy chain.
#[derive(Debug, Clone, Copy)]
pub(super) struct Site<'plan> {
    /// The dataset the `Scan` reads.
    pub(super) dataset: &'plan NormalizedName,
    /// The `Scan` itself.
    pub(super) scan: &'plan PlanNode,
    /// The row-policy nodes directly above the `Scan`, from the `Scan` up.
    pub(super) chain: &'plan [&'plan PlanNode],
}

/// The policy chains of a plan, and whether a row-policy node is in none (E5-6.1 (4)).
#[derive(Debug, Default)]
pub(super) struct Chains<'plan> {
    /// Each `Scan` outside a row-policy node, with its dataset and its chain, in plan order.
    sites: Vec<(&'plan NormalizedName, &'plan PlanNode, Vec<&'plan PlanNode>)>,
    /// Whether a row-policy node is not directly over a `Scan` through row-policy nodes.
    pub(super) orphan: bool,
}

impl<'plan> Chains<'plan> {
    /// The chains of `plan`. The `Scan` nodes inside a `SemiJoin`'s related rows are part of
    /// that node (E4-6.11), so they are not sites of their own.
    pub(super) fn of(plan: &'plan PlanNode) -> Self {
        let mut chains = Self::default();
        chains.visit(plan);
        chains
    }

    /// Every site, in plan order.
    pub(super) fn sites(&self) -> impl Iterator<Item = Site<'_>> {
        self.sites.iter().map(|(dataset, scan, chain)| Site {
            dataset,
            scan,
            chain: chain.as_slice(),
        })
    }

    fn visit(&mut self, node: &'plan PlanNode) {
        if node.is_row_policy_node() {
            self.chain_from(node);
            return;
        }
        if let Operation::Scan { dataset, .. } = node.operation() {
            self.sites.push((dataset, node, Vec::new()));
            return;
        }
        for input in node.inputs() {
            self.visit(input);
        }
    }

    /// Follows the row-policy nodes from `top` down to the node below them, which must be a
    /// `Scan`; otherwise the nodes are orphans, and the walk goes on below them.
    fn chain_from(&mut self, top: &'plan PlanNode) {
        let mut chain = vec![top];
        let mut below = top;
        while let Some(input) = below.row_policy_input() {
            below = input;
            if below.is_row_policy_node() {
                chain.push(below);
            } else {
                break;
            }
        }
        chain.reverse();
        match below.operation() {
            Operation::Scan { dataset, .. } if is_chain_shape(&chain) => {
                self.sites.push((dataset, below, chain));
            }
            _ => {
                self.orphan = true;
                self.visit(below);
            }
        }
    }
}

/// Whether `chain`, from the `Scan` up, is at most one `RowPolicy` and then `SemiJoin` nodes
/// (E4-4.0b): a `RowPolicy` above a `SemiJoin` is directly over no `Scan`.
fn is_chain_shape(chain: &[&PlanNode]) -> bool {
    chain
        .iter()
        .skip(1)
        .all(|node| matches!(node.operation(), Operation::SemiJoin(_)))
}

/// Whether the row-policy nodes `first` and `other` are the same node over any input: the
/// same kind, operation and origin (E5-6.1 (1)).
pub(super) fn same_node(first: &PlanNode, other: &PlanNode) -> bool {
    let same_operation = match (first.operation(), other.operation()) {
        (Operation::RowPolicy(first), Operation::RowPolicy(other)) => {
            first.same_except_input(other)
        }
        (Operation::SemiJoin(first), Operation::SemiJoin(other)) => first.same_except_input(other),
        _ => false,
    };
    same_operation && first.origin() == other.origin()
}

/// Whether the chains `first` and `other` are the same, node for node.
pub(super) fn same_chain(first: &[&PlanNode], other: &[&PlanNode]) -> bool {
    first.len() == other.len()
        && first
            .iter()
            .zip(other)
            .all(|(first, other)| same_node(first, other))
}
