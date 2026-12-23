//! Walks of a plan that visit each node once, a node shared by several readers included
//! (E4-6.5c, R13).

use std::collections::BTreeSet;

use super::PlanNode;

/// The nodes of a plan already visited, by identity: a node that several readers share, such
/// as the visible rows of a dataset (E4-6.5c), is one node however many readers reach it, so a
/// walk that skips the nodes it has visited takes time linear in the number of distinct nodes,
/// never in the number of paths to them.
#[derive(Debug, Clone, Default)]
pub struct VisitedNodes(BTreeSet<usize>);

impl VisitedNodes {
    /// Whether `node` is visited for the first time; it is visited from now on. A node is
    /// known by its address, which stays the same while the plan is borrowed.
    pub fn first_visit(&mut self, node: &PlanNode) -> bool {
        self.0.insert(std::ptr::from_ref(node).addr())
    }
}

impl PlanNode {
    /// Every distinct node of the plan rooted here, each once, in depth-first pre-order of
    /// [`PlanNode::inputs`]: a node shared by several readers (E4-6.5c) is listed at its first
    /// reader only.
    #[must_use]
    pub fn distinct_nodes(&self) -> Vec<&PlanNode> {
        let mut visited = VisitedNodes::default();
        let mut found = Vec::new();
        let mut pending = vec![self];
        while let Some(node) = pending.pop() {
            if !visited.first_visit(node) {
                continue;
            }
            found.push(node);
            pending.extend(node.inputs().into_iter().rev());
        }
        found
    }

    /// Whether some node of the plan rooted here satisfies `test`, each distinct node tested
    /// once (see [`PlanNode::distinct_nodes`]); the walk stops at the first that does.
    pub fn any_node(&self, mut test: impl FnMut(&PlanNode) -> bool) -> bool {
        let mut visited = VisitedNodes::default();
        let mut pending = vec![self];
        while let Some(node) = pending.pop() {
            if !visited.first_visit(node) {
                continue;
            }
            if test(node) {
                return true;
            }
            pending.extend(node.inputs().into_iter().rev());
        }
        false
    }
}
