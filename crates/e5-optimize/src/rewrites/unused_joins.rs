//! E5-3.1, E5-3.1a: removes the `Join` nodes whose dataset contributes no column, filter or policy.

mod replace_input;

use menura_representations::logical_plan::{LookupKey, Operation, OutputSchema, PlanNode};

use crate::column_reads::{ColumnNames, add_operation_reads};
use crate::context::RewriteContext;
use crate::plan_inputs::map_inputs;
use crate::plan_path::PlanPath;
use crate::record::{NodePath, RewriteOutcome, RewriteRecord, RewriteRule, RewriteSubject};
use replace_input::replace_input;

/// Applies the rewrite to `plan` and adds a record of every `Join` it removed to `records`.
/// Joins are examined from the last one of a chain backwards (E5-3.1a), and recorded in path
/// order (PLN-7.3). A used `Join` is not recorded: the rewrite is
/// considered only for an unused one, and is then never rejected (E5-3.8). It needs no
/// catalog state.
///
/// The joins under a `Snapshot` are not considered: the rows it reads besides its input are
/// joined like its input (E4-7.5, E4-7.6), so they must keep the same columns.
pub(super) fn rewrite(
    plan: &PlanNode,
    _context: &RewriteContext<'_>,
    records: &mut Vec<RewriteRecord>,
) -> Option<PlanNode> {
    if !has_join(plan) {
        return None;
    }
    Some(visit(
        plan,
        &PlanPath::default(),
        ColumnNames::new(),
        records,
    ))
}

/// The rewrite of `node`, at `path` in the input plan, where `reads` are the columns its
/// ancestors read. The set is handed down a chain of nodes of one input and copied only where
/// a node has several, so that a long chain, such as the `SemiJoin` nodes of many propagated
/// policies, is rewritten in time linear in its length (R13).
fn visit(
    node: &PlanNode,
    path: &PlanPath,
    mut reads: ColumnNames,
    records: &mut Vec<RewriteRecord>,
) -> PlanNode {
    if let Operation::Join { left, right, .. } = node.operation() {
        return visit_join(node, (left, right), path, reads, records);
    }
    add_operation_reads(node.operation(), &mut reads);
    match node.operation() {
        Operation::Deduplicate { .. } => visit_deduplicate(node, path, reads, records),
        Operation::Stitch { branches, .. } => {
            let branches = branches
                .iter()
                .enumerate()
                .map(|(position, branch)| {
                    visit(branch, &path.child(position), reads.clone(), records)
                })
                .collect();
            with_branches(node, branches)
        }
        Operation::Lookup { .. } => visit_lookup(node, path, &reads, records),
        Operation::Window { .. } => visit_window(node, path, reads, records),
        Operation::Rank { .. } => visit_rank(node, path, reads, records),
        Operation::Filter { input, .. }
        | Operation::ShiftedFilter { input, .. }
        | Operation::ToDate { input, .. }
        | Operation::Aggregate { input, .. }
        | Operation::Project { input, .. }
        | Operation::Sort { input, .. }
        | Operation::Limit { input, .. } => {
            let input = visit(input, &path.child(0), reads, records);
            rebuild(node, input)
        }
        Operation::RowPolicy(_) | Operation::SemiJoin(_) => {
            visit_row_policy(node, path, reads, records)
        }
        // The operations of integrity checks never occur in a query plan, and a `Join` is
        // rewritten by `visit_join` above. No rewrite crosses the boundary of a block of a
        // SQL-form query: a set operation, `DISTINCT` or window functions (SQN-7.1).
        Operation::Scan { .. }
        | Operation::SetOperation { .. }
        | Operation::Distinct { .. }
        | Operation::WindowFunctions { .. }
        | Operation::Periods { .. }
        | Operation::Population { .. }
        | Operation::Snapshot { .. }
        | Operation::PeriodRange { .. }
        | Operation::RelationJoin { .. }
        | Operation::FullJoin { .. }
        | Operation::Concatenate { .. }
        | Operation::Join { .. } => node.clone(),
    }
}

/// The rewrite of the `Deduplicate` `node`: its input is rewritten, and when that removes every
/// join below it, the `Deduplicate` is removed with its identity columns, which only a join
/// needs.
fn visit_deduplicate(
    node: &PlanNode,
    path: &PlanPath,
    reads: ColumnNames,
    records: &mut Vec<RewriteRecord>,
) -> PlanNode {
    let Operation::Deduplicate {
        input, identity, ..
    } = node.operation()
    else {
        return node.clone();
    };
    let rewritten = visit(input, &path.child(0), reads, records);
    if has_join(input) && !has_join(&rewritten) {
        let identity = identity.iter().map(|name| name.as_str().to_owned());
        without_columns(&rewritten, &identity.collect())
    } else {
        rebuild(node, rewritten)
    }
}

/// The rewrite of the row-policy node `node` (E4-6.11): its input is rewritten, and the node
/// itself is kept as E4 built it (E5-3.7).
fn visit_row_policy(
    node: &PlanNode,
    path: &PlanPath,
    reads: ColumnNames,
    records: &mut Vec<RewriteRecord>,
) -> PlanNode {
    match node.row_policy_input() {
        Some(input) => rebuild(node, visit(input, &path.child(0), reads, records)),
        None => node.clone(),
    }
}

/// The rewrite of the `Lookup` `node`: its result rows read `reads`, and its context query
/// also the columns the `Lookup` reads from it.
fn visit_lookup(
    node: &PlanNode,
    path: &PlanPath,
    reads: &ColumnNames,
    records: &mut Vec<RewriteRecord>,
) -> PlanNode {
    let value_reads = lookup_value_reads(node, reads);
    map_inputs(node, |position, input| {
        let input_reads = if position == 0 { reads } else { &value_reads };
        visit(input, &path.child(position), input_reads.clone(), records)
    })
}

/// The rewrite of the `Rank` `node`: its input is rewritten with the columns its ancestors and
/// the `Rank` read, without its rank outputs, which no branch reads (RNK-6.4, E5-3.1a).
fn visit_rank(
    node: &PlanNode,
    path: &PlanPath,
    mut reads: ColumnNames,
    records: &mut Vec<RewriteRecord>,
) -> PlanNode {
    let Operation::Rank { input, rankings } = node.operation() else {
        return node.clone();
    };
    for ranking in rankings {
        reads.remove(ranking.name.as_str());
    }
    let input = visit(input, &path.child(0), reads, records);
    rebuild(node, input)
}

/// The rewrite of the `Window` `node`: its input and the result rows it reads its periods
/// from are each rewritten, and its output keeps the columns still available (WIN-6.2).
fn visit_window(
    node: &PlanNode,
    path: &PlanPath,
    reads: ColumnNames,
    records: &mut Vec<RewriteRecord>,
) -> PlanNode {
    let Operation::Window { input, keys, .. } = node.operation() else {
        return node.clone();
    };
    let input = visit(input, &path.child(0), reads.clone(), records);
    let keys = visit(keys, &path.child(1), reads, records);
    map_inputs(&rebuild(node, input), |position, current| {
        if position == 1 {
            keys.clone()
        } else {
            current.clone()
        }
    })
}

/// The rewrite of the `Join` `node` of inputs `left` and `right`: removed when no later node
/// reads a column of `right`, else kept with its left input rewritten. `later_reads` are the
/// columns its ancestors read; a kept `Join` adds those of its own condition.
fn visit_join(
    node: &PlanNode,
    (left, right): (&PlanNode, &PlanNode),
    path: &PlanPath,
    mut later_reads: ColumnNames,
    records: &mut Vec<RewriteRecord>,
) -> PlanNode {
    // Only the columns the left input outputs can be read from it: keeping only them bounds
    // the columns passed down a join chain by the width of its nodes, so that the rewrite
    // stays linear in the length of the chain.
    if is_read(right, &later_reads) {
        add_operation_reads(node.operation(), &mut later_reads);
        let left = visit(
            left,
            &path.child(0),
            output_reads(left, &later_reads),
            records,
        );
        rebuild(node, left)
    } else {
        let later_reads = output_reads(left, &later_reads);
        let left = visit(left, &path.child(0), later_reads, records);
        records.push(record(path, RewriteOutcome::Applied));
        left
    }
}

/// The `Stitch` `node` with `branches` in place of its branches.
fn with_branches(node: &PlanNode, branches: Vec<PlanNode>) -> PlanNode {
    let Operation::Stitch { keys, columns, .. } = node.operation() else {
        return node.clone();
    };
    let operation = Operation::Stitch {
        branches,
        keys: keys.clone(),
        columns: columns.clone(),
    };
    PlanNode::new(operation, node.schema().clone(), node.origin().clone())
}

/// `reads` with the columns of the context query that the `Lookup` `node` reads: its value
/// keys and the components it attaches.
fn lookup_value_reads(node: &PlanNode, reads: &ColumnNames) -> ColumnNames {
    let mut value_reads = reads.clone();
    if let Operation::Lookup {
        mapping, columns, ..
    } = node.operation()
    {
        value_reads.extend(mapping.iter().map(|key| match key {
            LookupKey::Equal { value, .. } => value.as_str().to_owned(),
        }));
        value_reads.extend(
            columns
                .iter()
                .map(|column| column.value.as_str().to_owned()),
        );
    }
    value_reads
}

/// The columns of `reads` that `node` outputs.
fn output_reads(node: &PlanNode, reads: &ColumnNames) -> ColumnNames {
    node.schema()
        .columns()
        .iter()
        .map(|column| column.name.as_str())
        .filter(|name| reads.contains(*name))
        .map(str::to_owned)
        .collect()
}

/// Whether a column of the joined plan `right` is among `later_reads` (E5-3.1a).
fn is_read(right: &PlanNode, later_reads: &ColumnNames) -> bool {
    right
        .schema()
        .columns()
        .iter()
        .any(|column| later_reads.contains(column.name.as_str()))
}

/// Whether the plan rooted at `node` has a `Join`.
fn has_join(node: &PlanNode) -> bool {
    node.any_node(|found| matches!(found.operation(), Operation::Join { .. }))
}

/// `node` without the columns `removed`: in its schema and in the schemas of its chain of
/// `Filter`, `SemiJoin`, `ToDate`, `Window` and `Join` inputs down to the home `Scan`, whose `row_identity` goes
/// when it is removed (E4-4.0f).
fn without_columns(node: &PlanNode, removed: &ColumnNames) -> PlanNode {
    let schema = OutputSchema::new(
        node.schema()
            .columns()
            .iter()
            .filter(|column| !removed.contains(column.name.as_str()))
            .cloned()
            .collect(),
    );
    let operation = match node.operation() {
        Operation::Scan {
            dataset,
            row_identity,
        } => Operation::Scan {
            dataset: dataset.clone(),
            row_identity: row_identity
                .clone()
                .filter(|identity| !removed.contains(identity.as_str())),
        },
        Operation::Filter { input, .. }
        | Operation::ToDate { input, .. }
        | Operation::Window { input, .. }
        | Operation::Join { left: input, .. } => {
            replace_input(node.operation(), without_columns(input, removed))
        }
        Operation::RowPolicy(_) | Operation::SemiJoin(_) => match node.row_policy_input() {
            Some(input) => replace_input(node.operation(), without_columns(input, removed)),
            None => node.operation().clone(),
        },
        _ => node.operation().clone(),
    };
    PlanNode::new(operation, schema, node.origin().clone())
}

/// `node` with its first input replaced by `input`. A node whose output holds the columns of
/// its first input keeps only the columns that are still available (E4-3.11).
fn rebuild(node: &PlanNode, input: PlanNode) -> PlanNode {
    let keeps_input_columns = matches!(
        node.operation(),
        Operation::Filter { .. }
            | Operation::Deduplicate { .. }
            | Operation::RowPolicy(_)
            | Operation::SemiJoin(_)
    );
    let input_unchanged = node
        .inputs()
        .first()
        .is_some_and(|before| before.schema().is_shared_with(input.schema()));
    if keeps_input_columns && input_unchanged {
        let operation = replace_input(node.operation(), input);
        return PlanNode::new(operation, node.schema().clone(), node.origin().clone());
    }
    let operation = replace_input(node.operation(), input);
    let available: Option<ColumnNames> = match &operation {
        Operation::Filter { input, .. } | Operation::Deduplicate { input, .. } => {
            Some(column_names(&[input]))
        }
        Operation::RowPolicy(row_policy) => Some(column_names(&[row_policy.input()])),
        Operation::SemiJoin(semi_join) => Some(column_names(&[semi_join.input()])),
        Operation::Join { left, right, .. } => Some(column_names(&[left, right])),
        Operation::ToDate { input, period, .. } | Operation::Window { input, period, .. } => {
            let mut available = column_names(&[input]);
            available.insert(period.as_str().to_owned());
            Some(available)
        }
        _ => None,
    };
    let schema = match available {
        Some(available) => OutputSchema::new(
            node.schema()
                .columns()
                .iter()
                .filter(|column| available.contains(column.name.as_str()))
                .cloned()
                .collect(),
        ),
        None => node.schema().clone(),
    };
    PlanNode::new(operation, schema, node.origin().clone())
}

/// The names of the columns of `nodes`.
fn column_names(nodes: &[&PlanNode]) -> ColumnNames {
    nodes
        .iter()
        .flat_map(|node| node.schema().columns())
        .map(|column| column.name.as_str().to_owned())
        .collect()
}

/// The record of E5-3.1 for the `Join` at `path` with `outcome`.
fn record(path: &PlanPath, outcome: RewriteOutcome) -> RewriteRecord {
    RewriteRecord {
        rule: RewriteRule::RemoveUnusedJoins,
        subject: RewriteSubject::Node(NodePath::new(path.steps())),
        outcome,
    }
}
