//! What the applied rewrites E5 recorded say about the plans (E5-6.1 (3), (3a)): the home
//! `RowPolicy` of each branch E5-3.6 folded, in the output plan, and the parts of the plan E4
//! built whose `Scan` nodes a rewrite dropped.
//!
//! A record names a node of the input plan of its rewrite (E5-3.8). E5-3.1 runs first, so its
//! paths are paths of the plan E4 built. E5-3.1 to E5-3.3 change only what is below a branch's
//! `Aggregate`, so the paths of E5-3.4, which name `Stitch` branches, are paths of that plan
//! too. E5-3.4 to E5-3.6 change nothing above a branch's `Aggregate` but the branches E5-3.4
//! merged away, so the path of an E5-3.6 record leads, in the output plan, to the `Aggregate` of
//! the branch it folded, and, in the plan E4 built, to the same branch once each step skips the
//! branches E5-3.4 merged away before it.

use menura_e5_optimize::{RewriteOutcome, RewriteRecord, RewriteRule, RewriteSubject};
use menura_representations::logical_plan::{Operation, PlanNode};

/// The applied rewrites of E5 that change which `Scan` nodes a plan reads, and how.
#[derive(Debug, Default)]
pub(super) struct Recorded<'plans> {
    /// The home `RowPolicy` of each branch E5-3.6 folded, in the output plan (E5-6.1 (3a)).
    pub(super) folded: Vec<&'plans PlanNode>,
    /// The nodes of the plan E4 built whose `Scan` nodes an applied rewrite dropped: the joined
    /// rows of a `Join` E5-3.1 removed, a branch E5-3.4 merged away, and a branch E5-3.6 folded
    /// (E5-6.1 (3)). A record whose node is not one of these, as the records of a query with a
    /// join name the root (SQJ-6.1), names that whole node.
    pub(super) dropped: Vec<&'plans PlanNode>,
}

impl<'plans> Recorded<'plans> {
    /// What `records`, the records of E5, say about `planned`, the plan E4 built, and
    /// `optimized`, the output plan of E5.
    pub(super) fn of(
        records: &[RewriteRecord],
        planned: &'plans PlanNode,
        optimized: &'plans PlanNode,
    ) -> Self {
        let applied = |rule: RewriteRule| {
            records
                .iter()
                .filter_map(move |record| match &record.subject {
                    RewriteSubject::Node(path)
                        if record.rule == rule && record.outcome == RewriteOutcome::Applied =>
                    {
                        Some(path.steps())
                    }
                    _ => None,
                })
        };
        let merged: Vec<&[usize]> = applied(RewriteRule::MergeScans).collect();
        let mut recorded = Self::default();
        for steps in applied(RewriteRule::RemoveUnusedJoins) {
            recorded
                .dropped
                .extend(node_at(planned, steps).map(joined_rows));
        }
        for steps in &merged {
            recorded.dropped.extend(node_at(planned, steps));
        }
        for steps in applied(RewriteRule::FoldConstants) {
            let Some((branch, depth)) = branch_at(optimized, steps) else {
                continue;
            };
            recorded.folded.extend(home_row_policy(branch));
            let before_merges = steps.get(..depth).unwrap_or_default();
            recorded
                .dropped
                .extend(planned_branch(planned, before_merges, &merged));
        }
        recorded
    }
}

/// The node of `plan` at `steps`, the input indexes from the root (E5-3.8).
fn node_at<'plan>(plan: &'plan PlanNode, steps: &[usize]) -> Option<&'plan PlanNode> {
    steps
        .iter()
        .try_fold(plan, |node, step| node.inputs().get(*step).copied())
}

/// The joined rows of `node` when it is a `Join`, which E5-3.1 removes with it; `node`
/// itself otherwise.
fn joined_rows(node: &PlanNode) -> &PlanNode {
    match node.operation() {
        Operation::Join { right, .. } => right,
        _ => node,
    }
}

/// The first `Aggregate` on the path `steps` of `plan`, with the number of steps that lead to
/// it: the branch an E5-3.6 record names (E5-3.6 runs only through the nodes above a branch).
fn branch_at<'plan>(plan: &'plan PlanNode, steps: &[usize]) -> Option<(&'plan PlanNode, usize)> {
    let mut node = plan;
    for (depth, step) in steps.iter().enumerate() {
        if matches!(node.operation(), Operation::Aggregate { .. }) {
            return Some((node, depth));
        }
        node = node.inputs().get(*step).copied()?;
    }
    matches!(node.operation(), Operation::Aggregate { .. }).then_some((node, steps.len()))
}

/// The home `RowPolicy` of the folded `branch`, an `Aggregate`: the first row-policy node down
/// its first inputs, when it is a `RowPolicy` directly over a `Scan`. Folding keeps the
/// `Project`, query filter and `Join` nodes of the branch and drops what is between them and
/// that `RowPolicy` (E5-3.6).
fn home_row_policy(branch: &PlanNode) -> Option<&PlanNode> {
    let mut node = branch;
    while !node.is_row_policy_node() {
        node = node.inputs().first().copied()?;
    }
    let home_scan = node
        .row_policy_input()
        .is_some_and(|input| matches!(input.operation(), Operation::Scan { .. }));
    (matches!(node.operation(), Operation::RowPolicy(_)) && home_scan).then_some(node)
}

/// The node of `planned`, the plan E4 built, that the path `steps` of a plan after E5-3.4
/// names: at each step, the index skips the inputs that `merged`, the paths of the branches
/// E5-3.4 merged away, name under the node reached so far.
fn planned_branch<'plan>(
    planned: &'plan PlanNode,
    steps: &[usize],
    merged: &[&[usize]],
) -> Option<&'plan PlanNode> {
    let mut node = planned;
    let mut path: Vec<usize> = Vec::with_capacity(steps.len());
    for step in steps {
        let removed: Vec<usize> = merged
            .iter()
            .filter_map(|merged| match merged.split_last() {
                Some((last, parent)) if parent == path.as_slice() => Some(*last),
                _ => None,
            })
            .collect();
        let index = (0..node.inputs().len())
            .filter(|index| !removed.contains(index))
            .nth(*step)?;
        path.push(index);
        node = node.inputs().get(index).copied()?;
    }
    Some(node)
}
