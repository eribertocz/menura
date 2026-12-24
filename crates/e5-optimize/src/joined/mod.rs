//! E5 for a SQL-form query with a join (SQJ-7): the rewrites of E5-3 under the conditions of
//! SQJ-7.1 to SQJ-7.6, recorded with the subjects of SQJ-6.1. Every branch reads the same
//! joined rows, so a rewrite of a join changes them for every branch alike, and E6 still writes
//! them once (E6-4.12).

mod branch;
mod conditions;
mod rules;
mod shared;
mod summaries;

use menura_model::explanation::ExplanationEntry;
use menura_representations::bound_query::BoundJoins;
use menura_representations::logical_plan::{Operation, PlanNode, StitchColumn};

use crate::context::RewriteContext;
use crate::plan_inputs::map_inputs;
use crate::record::RewriteRecord;
use rules::{Branch, Rewrites};
use shared::SharedRows;

/// The plan, records and explanation entries of E5 for a query with a join.
pub(crate) struct JoinedOptimization {
    pub(crate) plan: PlanNode,
    pub(crate) records: Vec<RewriteRecord>,
    pub(crate) explanation: Vec<ExplanationEntry>,
}

/// Rewrites `plan`, the plan E4 built for a query whose relations and joins are `joins`, in the
/// order of E5-3 (SQJ-7). A plan whose rows are not made of the nodes E4 builds is returned
/// unchanged, with no record.
pub(crate) fn optimize_joined(
    plan: &PlanNode,
    context: &RewriteContext<'_>,
    joins: &BoundJoins,
) -> JoinedOptimization {
    let unchanged = || JoinedOptimization {
        plan: plan.clone(),
        records: Vec::new(),
        explanation: Vec::new(),
    };
    let Some(rows) = rows_node(plan) else {
        return unchanged();
    };
    let Some((branches, stitch)) = branches_of(rows) else {
        return unchanged();
    };
    let Some(shared) = branches
        .first()
        .and_then(|branch| SharedRows::of(&branch.shared))
    else {
        return unchanged();
    };
    let mut rewrites = Rewrites::new(context, joins, shared, branches);
    rewrites.run();
    let (shared, branches, records, explanation) = rewrites.finish();
    let Some(shared_plan) = shared.plan() else {
        return unchanged();
    };
    let rebuilt = rebuild_rows(rows, &branches, &shared_plan, stitch.as_ref());
    JoinedOptimization {
        plan: replace_rows(plan, rebuilt),
        records,
        explanation,
    }
}

/// The node of `plan` that holds its rows: the `Stitch` of its branches, or its one branch
/// `Aggregate`, under its `Limit`, `Sort` and `Project` nodes.
fn rows_node(plan: &PlanNode) -> Option<&PlanNode> {
    let mut node = plan;
    loop {
        match node.operation() {
            Operation::Stitch { .. } | Operation::Aggregate { .. } => return Some(node),
            Operation::Limit { input, .. }
            | Operation::Sort { input, .. }
            | Operation::Project { input, .. } => node = input,
            _ => return None,
        }
    }
}

/// `plan` with its rows node, found as [`rows_node`] finds it, replaced by `rows`.
fn replace_rows(plan: &PlanNode, rows: PlanNode) -> PlanNode {
    match plan.operation() {
        Operation::Stitch { .. } | Operation::Aggregate { .. } => rows,
        _ => map_inputs(plan, |_, input| replace_rows(input, rows.clone())),
    }
}

/// The branches of `rows`, in branch order, with the stitch columns when there are several.
fn branches_of(rows: &PlanNode) -> Option<(Vec<Branch>, Option<StitchShape>)> {
    match rows.operation() {
        Operation::Stitch {
            branches,
            keys,
            columns,
        } => {
            let parsed = branches
                .iter()
                .map(Branch::of)
                .collect::<Option<Vec<_>>>()?;
            Some((
                parsed,
                Some(StitchShape {
                    keys: keys.clone(),
                    columns: columns.clone(),
                    node: rows.clone(),
                }),
            ))
        }
        Operation::Aggregate { .. } => Some((vec![Branch::of(rows)?], None)),
        _ => None,
    }
}

/// The `Stitch` of several branches: its keys, columns and node.
struct StitchShape {
    keys: Vec<menura_representations::names::ColumnName>,
    columns: Vec<StitchColumn>,
    node: PlanNode,
}

/// The rows node of the rewritten plan: each branch over `shared`, stitched when several
/// remain; one remaining branch takes the place of the `Stitch` (E5-3.4a).
fn rebuild_rows(
    rows: &PlanNode,
    branches: &[Branch],
    shared: &PlanNode,
    stitch: Option<&StitchShape>,
) -> PlanNode {
    let plans: Vec<PlanNode> = branches.iter().map(|branch| branch.plan(shared)).collect();
    match (stitch, plans.as_slice()) {
        (_, [only]) => only.clone(),
        (Some(stitch), _) => {
            let columns = branches
                .iter()
                .enumerate()
                .flat_map(|(position, branch)| {
                    branch
                        .component_names()
                        .into_iter()
                        .filter_map(move |name| {
                            stitch
                                .columns
                                .iter()
                                .find(|column| column.name == name)
                                .map(|column| StitchColumn {
                                    branch: position,
                                    ..column.clone()
                                })
                        })
                })
                .collect();
            PlanNode::new(
                Operation::Stitch {
                    branches: plans,
                    keys: stitch.keys.clone(),
                    columns,
                },
                stitch.node.schema().clone(),
                stitch.node.origin().clone(),
            )
        }
        (None, _) => rows.clone(),
    }
}
