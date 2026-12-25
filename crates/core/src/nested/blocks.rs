//! One block of a query with nested queries: bound, planned and optimized on its own, with the
//! plans of its nested queries in place of their virtual datasets (SQN-4, SQN-7.1).

use menura_contracts::types::common::Step;
use menura_e2_bind::{NestedBlock, SUBQUERY_VALUE, VirtualKind, VirtualRelation, bind};
use menura_e4_plan::nested::{
    NestedRead, nested_limit, splice, unaggregated, with_distinct, with_having, without_hidden,
};
use menura_e5_optimize::{optimize, optimize_without_summaries};
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::internal_model::NormalizedName;
use menura_representations::bound_query::{
    AuthorizationDecision, AuthorizedObject, BoundQuery, BoundQueryParts,
};
use menura_representations::columns::{Columns, OutputColumn};
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use super::lookup_entries::without_lookup_joins;
use super::set_operations::compile_relation;
use super::virtual_datasets::virtual_dataset;
use crate::compile::Trace;
use crate::handle::Handle;
use crate::planning::logical_plan;
use crate::policy_check::checked_generation;
use crate::stop::{Stop, bind_stop, plan_stop};

/// A block compiled: its plan before and after E5, with the plans of its nested queries
/// spliced in, and its bound query without its hidden columns.
pub(super) struct CompiledBlock {
    pub(super) planned: PlanNode,
    pub(super) optimized: PlanNode,
    pub(super) bound: BoundQuery,
    /// The nested queries the block reads, for its lineage (SQN-7.5).
    pub(super) reads: Vec<BlockRead>,
    /// For a set operation, its operands, whose columns at each position its column reads
    /// (SQN-7.5); empty for a block.
    pub(super) operands: Vec<CompiledBlock>,
    /// For the relation of a block's window functions, the positions of the columns each
    /// window column reads, after the columns of its bound query (SQN-6.6); empty otherwise.
    pub(super) windows: Vec<Vec<usize>>,
}

/// A nested query a block reads through a virtual dataset.
pub(super) struct BlockRead {
    /// The virtual dataset.
    pub(super) dataset: NormalizedName,
    /// Its fields, in the column order of the nested query.
    pub(super) fields: Vec<NormalizedName>,
    /// Whether it is a scalar subquery.
    pub(super) scalar: bool,
    /// Each metric of the virtual dataset, an ordinary aggregate of the reading block, with
    /// the positions of the fields it reads (SQN-4.1, SQN-7.5).
    pub(super) metric_fields: Vec<(NormalizedName, Vec<usize>)>,
    /// The nested query, compiled.
    pub(super) block: CompiledBlock,
}

/// Compiles `block`, whose subjects have the prefix `path` (SQN-7.4) and whose branches may
/// read a summary when `summaries` holds (SQN-7.1), recording its authorization decisions and
/// explanation entries in `trace`.
///
/// # Errors
///
/// The first error of its nested queries, in query order, then its own.
pub(super) fn compile_block(
    handle: &Handle,
    block: &NestedBlock,
    (path, summaries): (&str, bool),
    context: &AdmittedSecurityContext,
    trace: &mut Trace,
) -> Result<CompiledBlock, Stop> {
    let mut reads = Vec::new();
    for relation in &block.relations {
        let inner_path = format!("{path}{}", relation.kind.path());
        reads.push(compile_relation(
            handle,
            relation,
            &inner_path,
            context,
            trace,
        )?);
    }
    let local = local_handle(handle, &block.relations, &reads);
    let (bound, mut entries) = bound_block(&local, block, context, trace)?;
    let (planned, optimized) = planned_block(&local, &bound, (context, summaries), &mut entries)?;
    let mut planned = shaped(&planned, block)?;
    let mut optimized = shaped(&optimized, block)?;
    for (relation, read) in block.relations.iter().zip(&reads) {
        planned = spliced(&planned, relation, &read.planned)?;
        optimized = spliced(&optimized, relation, &read.optimized)?;
        entries.extend(lookup_entry(relation));
    }
    let entries = without_lookup_joins(entries, block);
    trace
        .entries
        .extend(entries.into_iter().map(|entry| prefixed(entry, path)));
    Ok(CompiledBlock {
        planned,
        optimized,
        bound: visible_bound(&bound, block.visible),
        reads: block_reads(&block.relations, reads),
        operands: Vec::new(),
        windows: Vec::new(),
    })
}

/// The bound query of `block` over `local`, the model with its virtual datasets, and its
/// explanation entries so far. Its authorization decisions, but those on virtual datasets,
/// are recorded in `trace`.
fn bound_block(
    local: &Handle,
    block: &NestedBlock,
    context: &AdmittedSecurityContext,
    trace: &mut Trace,
) -> Result<(BoundQuery, Vec<ExplanationEntry>), Stop> {
    let (model, index) = (local.model(), local.authorization_index());
    let bound = bind(&block.tree, model, index, context).map_err(bind_stop)?;
    trace.authorization.extend(
        bound
            .authorization()
            .iter()
            .filter(|decision| !is_virtual_decision(decision, &block.relations))
            .cloned(),
    );
    let mut entries: Vec<ExplanationEntry> = block.entries.clone();
    entries.extend(menura_e2_bind::explanation(&block.tree, &bound, context));
    Ok((bound, entries))
}

/// The plan of `bound` before and after E5, checked as E5-8 checks a query's, adding the
/// explanation entries of E3 to E5 to `entries`; E5 gives its branches a summary only when
/// `summaries` holds (SQN-7.1).
fn planned_block(
    local: &Handle,
    bound: &BoundQuery,
    (context, summaries): (&AdmittedSecurityContext, bool),
    entries: &mut Vec<ExplanationEntry>,
) -> Result<(PlanNode, PlanNode), Stop> {
    let model = local.model();
    let mut block_trace = Trace {
        authorization: Vec::new(),
        entries: Vec::new(),
        rankings: Vec::new(),
        row_policies: Vec::new(),
    };
    let planned = logical_plan(local, bound, context, &mut block_trace)?;
    entries.append(&mut block_trace.entries);
    let optimize = if summaries {
        optimize
    } else {
        optimize_without_summaries
    };
    let optimized = optimize(
        &planned,
        bound,
        model,
        local.catalog_schema(),
        local.catalog_state(),
    );
    checked_generation(&planned, &optimized, model, || Ok(()))?;
    entries.extend_from_slice(optimized.explanation());
    Ok((planned, optimized.into_plan()))
}

/// `plan` with `inner`, the plan of the nested query of `relation`, in place of the `Scan` of
/// its virtual dataset (SQN-4.6, SQN-4.8).
fn spliced(
    plan: &PlanNode,
    relation: &VirtualRelation,
    inner: &PlanNode,
) -> Result<PlanNode, Stop> {
    let fields = relation.field_names();
    let value = NormalizedName::new(SUBQUERY_VALUE);
    let read = NestedRead {
        dataset: &relation.dataset,
        fields: &fields,
        plan: inner,
        scalar_value: matches!(relation.kind, VirtualKind::Subquery { .. }).then_some(&value),
    };
    splice(plan, read).map_err(|error| plan_stop(&error))
}

/// The nested queries `reads` of `relations`, kept for lineage.
fn block_reads(relations: &[VirtualRelation], reads: Vec<CompiledBlock>) -> Vec<BlockRead> {
    relations
        .iter()
        .zip(reads)
        .map(|(relation, block)| BlockRead {
            dataset: relation.dataset.clone(),
            fields: relation.field_names(),
            scalar: matches!(relation.kind, VirtualKind::Subquery { .. }),
            metric_fields: metric_fields(relation),
            block,
        })
        .collect()
}

/// Each metric of the virtual dataset of `relation` with the positions of the fields it reads.
fn metric_fields(relation: &VirtualRelation) -> Vec<(NormalizedName, Vec<usize>)> {
    let fields = relation.field_names();
    relation
        .metrics
        .iter()
        .map(|metric| {
            let mut positions: Vec<usize> =
                crate::lineage::references::plain_references(&metric.expression)
                    .into_iter()
                    .filter_map(|reference| {
                        let name = NormalizedName::new(reference.name.text());
                        fields.iter().position(|field| *field == name)
                    })
                    .collect();
            positions.sort_unstable();
            positions.dedup();
            (NormalizedName::new(&metric.name), positions)
        })
        .collect()
}

/// `handle` with the virtual dataset of each of `relations`, whose plans are `reads`.
fn local_handle(handle: &Handle, relations: &[VirtualRelation], reads: &[CompiledBlock]) -> Handle {
    if relations.is_empty() {
        return handle.clone();
    }
    let datasets = relations
        .iter()
        .zip(reads)
        .map(|(relation, read)| virtual_dataset(relation, &read.optimized))
        .collect();
    handle.with_datasets(datasets)
}

/// `plan`, the plan of the query of `block`, with the nodes that give the block its shape:
/// the rows of an unaggregated block (SQN-4.4), its `HAVING` (SQN-4.5), the order and limit of
/// a nested query (SQN-4.7), then the `Project` that leaves out its hidden columns.
fn shaped(plan: &PlanNode, block: &NestedBlock) -> Result<PlanNode, Stop> {
    let stop = |error| plan_stop(&error);
    let mut plan = if block.unaggregated {
        unaggregated(plan).map_err(stop)?
    } else {
        plan.clone()
    };
    if let Some(having) = &block.having {
        let outputs: Vec<String> = block
            .tree
            .columns()
            .iter()
            .map(|column| match column {
                OutputColumn::Dimension(dimension) => dimension.output_name.as_str().to_owned(),
                OutputColumn::Metric(metric) => metric.output_name.as_str().to_owned(),
            })
            .collect();
        plan = with_having(&plan, &having.predicate, &outputs, &having.origin).map_err(stop)?;
    }
    if block.distinct {
        plan = with_distinct(&plan, block.visible).map_err(stop)?;
    }
    if let Some(limit) = &block.nested_limit {
        plan = nested_limit(&plan, block.visible, limit.rows, &limit.origin);
    }
    without_hidden(plan, block.visible).map_err(stop)
}

/// `bound` without its columns after the first `visible` and the order items that read them.
fn visible_bound(bound: &BoundQuery, visible: usize) -> BoundQuery {
    let columns: Vec<_> = bound.columns().iter().take(visible).cloned().collect();
    let parts = BoundQueryParts {
        filters: bound.filters().to_vec(),
        date_range: bound.date_range().cloned(),
        paths: bound.paths().to_vec(),
        order: bound
            .order()
            .iter()
            .filter(|item| item.column < visible)
            .cloned()
            .collect(),
        limit: bound.limit().cloned(),
        rankings: bound.rankings().to_vec(),
        authorization: bound.authorization().to_vec(),
        subgraph: bound.subgraph().clone(),
        joins: bound.joins().cloned(),
        grouping: bound.grouping().cloned(),
    };
    BoundQuery::new(
        Columns::in_select_order(columns),
        bound.time().clone(),
        parts,
    )
}

/// Whether `decision` is about a virtual dataset of `relations`, which the user never names.
fn is_virtual_decision(decision: &AuthorizationDecision, relations: &[VirtualRelation]) -> bool {
    let dataset = match &decision.object {
        AuthorizedObject::Dataset(dataset) => dataset,
        AuthorizedObject::Field(path) => &path.dataset,
        AuthorizedObject::Metric(_) => return false,
    };
    relations
        .iter()
        .any(|relation| &relation.dataset == dataset)
}

/// The `SQN-4.8` entry of `relation` when it is a scalar subquery (SQN-7.4).
fn lookup_entry(relation: &VirtualRelation) -> Option<ExplanationEntry> {
    let VirtualKind::Subquery { number, keys } = &relation.kind else {
        return None;
    };
    let reason = if keys.is_empty() {
        "an uncorrelated scalar subquery, whose one row is looked up for every row".to_owned()
    } else {
        format!(
            "a correlated scalar subquery, whose row for each value of its correlation keys {} \
             is looked up for each row",
            keys.join(", ")
        )
    };
    Some(ExplanationEntry {
        code: "SQN-4.8",
        step: Step::E4,
        subject: Subject::Relation(format!("subquery:{number}")),
        decision: "lookup".to_owned(),
        reason,
    })
}

/// `entry` with its subject prefixed by `path`, when the entry is inside a nested query.
fn prefixed(entry: ExplanationEntry, path: &str) -> ExplanationEntry {
    if path.is_empty() {
        return entry;
    }
    ExplanationEntry {
        subject: Subject::Nested {
            path: path.to_owned(),
            subject: Box::new(entry.subject),
        },
        ..entry
    }
}
