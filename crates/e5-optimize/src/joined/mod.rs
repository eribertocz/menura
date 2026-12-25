//! E5 for a SQL-form query with a join (SQJ-7): the rewrites of E5-3 under the conditions of
//! SQJ-7.1 to SQJ-7.6, recorded with the subjects of SQJ-6.1. Every branch reads the same
//! joined rows, so a rewrite of a join changes them for every branch alike, and E6 still writes
//! them once (E6-4.12).

mod branch;
mod conditions;
mod rules;
mod shared;
mod special;
mod summaries;

use menura_model::explanation::ExplanationEntry;
use menura_representations::bound_query::BoundJoins;
use menura_representations::logical_plan::{Operation, PlanNode, StitchColumn};

use crate::checked::node;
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
/// order of E5-3 (SQJ-7): the rows of the query, which read a summary only when `summaries`
/// holds (SQN-7.1), then those of each context or window query in the order of E4-8.8, whose
/// branches never read a summary (SQJ-6.4, SQJ-7.10). Rows not made of the nodes E4 builds are
/// kept unchanged, with no record.
pub(crate) fn optimize_joined(
    plan: &PlanNode,
    context: &RewriteContext<'_>,
    joins: &BoundJoins,
    summaries: bool,
) -> JoinedOptimization {
    let mut optimization = JoinedOptimization {
        plan: plan.clone(),
        records: Vec::new(),
        explanation: Vec::new(),
    };
    let mut rewritten = Vec::new();
    let rows = Rows {
        context,
        joins,
        summaries,
    };
    optimization.plan = optimized_node(plan, &rows, &mut optimization, &mut rewritten);
    optimization
}

/// What every rows rewrite of a query reads: the context, the relations and joins of the
/// query, and whether its rows may read a summary.
struct Rows<'context, 'a> {
    context: &'context RewriteContext<'a>,
    joins: &'context BoundJoins,
    summaries: bool,
}

/// `node`, a node of the plan above its rows, with its rows and the value of each of its
/// `Lookup` nodes rewritten, in that order; the records and entries are added to `optimization`
/// and each rewritten rows or `Lookup` node, with its original, to `rewritten`, so that a
/// `Window` that reads the result rows as its keys (WIN-6.2) reads them rewritten.
fn optimized_node(
    node: &PlanNode,
    query_rows: &Rows<'_, '_>,
    optimization: &mut JoinedOptimization,
    rewritten: &mut Vec<(PlanNode, PlanNode)>,
) -> PlanNode {
    let (context, joins) = (query_rows.context, query_rows.joins);
    match node.operation() {
        Operation::Stitch { .. } | Operation::Aggregate { .. } => {
            let rows = optimized_rows(node, context, joins, query_rows.summaries, optimization);
            rewritten.push((node.clone(), rows.clone()));
            rows
        }
        Operation::Lookup { .. } => {
            let lookup = map_inputs(node, |index, input| {
                if index == 0 {
                    return optimized_node(input, query_rows, optimization, rewritten);
                }
                let value = optimized_value(input, context, joins, optimization);
                rewritten.iter().fold(value, |value, (original, rows)| {
                    special::replaced(&value, original, rows)
                })
            });
            rewritten.push((node.clone(), lookup.clone()));
            lookup
        }
        Operation::Limit { .. } | Operation::Sort { .. } | Operation::Project { .. } => {
            map_inputs(node, |_, input| {
                optimized_node(input, query_rows, optimization, rewritten)
            })
        }
        _ => node.clone(),
    }
}

/// `value`, the context or window query of a `Lookup`, with its rows rewritten, under the
/// `Project` E4 may put above them (E4-8.7).
fn optimized_value(
    value: &PlanNode,
    context: &RewriteContext<'_>,
    joins: &BoundJoins,
    optimization: &mut JoinedOptimization,
) -> PlanNode {
    match value.operation() {
        Operation::Stitch { .. } | Operation::Aggregate { .. } => {
            optimized_rows(value, context, joins, false, optimization)
        }
        Operation::Project { .. } => map_inputs(value, |_, input| {
            optimized_value(input, context, joins, optimization)
        }),
        _ => value.clone(),
    }
}

/// `rows`, the `Stitch` of the branches of a query or its one branch, rewritten by E5-3.1 to
/// E5-3.6, E5-3.5 only when `summaries` holds; unchanged, with no record, when its branches
/// are not made of the nodes E4 builds.
fn optimized_rows(
    rows: &PlanNode,
    context: &RewriteContext<'_>,
    joins: &BoundJoins,
    summaries: bool,
    optimization: &mut JoinedOptimization,
) -> PlanNode {
    let Some((branches, stitch)) = branches_of(rows) else {
        return rows.clone();
    };
    let Some(shared) = branches
        .first()
        .and_then(|branch| SharedRows::of(&branch.shared))
    else {
        return rows.clone();
    };
    let mut rewrites = Rewrites::new(context, joins, shared, branches, summaries);
    rewrites.run();
    let (shared, branches, records, explanation) = rewrites.finish();
    let Some(rebuilt) = shared
        .plan()
        .and_then(|shared_plan| rebuild_rows(rows, &branches, &shared_plan, stitch.as_ref()))
    else {
        return rows.clone();
    };
    optimization.records.extend(records);
    optimization.explanation.extend(explanation);
    rebuilt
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
/// remain; one remaining branch takes the place of the `Stitch` (E5-3.4a). `None` when a
/// node's schema breaks its operation's (E4-3).
fn rebuild_rows(
    rows: &PlanNode,
    branches: &[Branch],
    shared: &PlanNode,
    stitch: Option<&StitchShape>,
) -> Option<PlanNode> {
    let plans: Vec<PlanNode> = branches
        .iter()
        .map(|branch| branch.plan(shared))
        .collect::<Option<_>>()?;
    match (stitch, plans.as_slice()) {
        (_, [only]) => Some(only.clone()),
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
            node(
                Operation::Stitch {
                    branches: plans,
                    keys: stitch.keys.clone(),
                    columns,
                },
                stitch.node.schema().clone(),
                stitch.node.origin().clone(),
            )
        }
        (None, _) => Some(rows.clone()),
    }
}
