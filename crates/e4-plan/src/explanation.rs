//! The decisions E4 records in the explanation (PLN-7.3), in the order of that table: each
//! `Deduplicate` (E4-4.0e), each `left` join that can produce a NULL group (E4-4.1), each
//! `Join` along a temporal relationship (VAL-2.8, VAL-2.24), each context query (E4-8.2), each
//! window query (WIN-6.1, WIN-6.5), then
//! each propagated row policy (E4-6.5, E4-6.10). The branches of
//! the context queries follow those of the query (E4-8.8).

use std::collections::{BTreeMap, BTreeSet};

use menura_contracts::types::common::Step;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::internal_model::{Dataset, InternalModel, NormalizedName};
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::{Operation, PlanNode};
use menura_representations::paths::{Branch, Branches, QueryElement};

use crate::context::ContextQuery;
use crate::error::PlanError;
use crate::followed::{PolicyGraph, PolicyIndex};
use crate::joined::explanation as joined_explanation;
use crate::metrics::planned_metrics;
use crate::plan_index::PlanIndex;
use crate::policy_visits::visit_order;
use crate::query_policies::visit_roots;
use crate::{ContextBranches, PlanInputs};

/// The entries of E4 for `plan`, the plan [`crate::build_plan`] built from `branches` and
/// `query` over `model`. The policies an entry names are those of the `RowPolicy` nodes of
/// `plan`, never computed again (E4-6.13).
///
/// # Errors
///
/// [`PlanError::Invariant`] for an input that [`crate::build_plan`] rejects the same way.
pub fn explanation<'input>(
    plan: &PlanNode,
    branches: &'input Branches,
    query: &'input BoundQuery,
    model: &'input InternalModel,
) -> Result<Vec<ExplanationEntry>, PlanError> {
    let inputs = PlanInputs {
        branches,
        query,
        contexts: &[],
    };
    explanation_with_contexts(plan, &inputs, model, &PlanIndex::new(model))
}

/// The entries of E4 for `plan`, the plan [`crate::build_plan_with_contexts`] built from
/// `inputs` over `model`, whose per-model index is `index`, its policies read from the
/// `RowPolicy` nodes of `plan` (E4-6.13).
///
/// # Errors
///
/// [`PlanError::Invariant`] for an input that [`crate::build_plan_with_contexts`] rejects the
/// same way.
pub fn explanation_with_contexts(
    plan: &PlanNode,
    inputs: &PlanInputs<'_>,
    model: &InternalModel,
    index: &PlanIndex,
) -> Result<Vec<ExplanationEntry>, PlanError> {
    if let Some(joins) = inputs.query.joins() {
        let mut entries = joined_explanation::entries(inputs.branches, joins, inputs.contexts);
        entries.extend(special_queries(inputs.contexts));
        let roots = joined_explanation::policy_roots(inputs.branches, joins, model)?;
        entries.extend(propagated_policies(roots, plan, model, index.policies()));
        return Ok(entries);
    }
    let mut entries = deduplications(plan);
    let dimensions = inputs.query.columns().dimensions().count();
    for branch in inputs.branches.as_slice() {
        entries.extend(null_groups(branch, dimensions, model));
    }
    for context in inputs.contexts {
        let dimensions = context.context.query().columns().dimensions().count();
        for branch in context.branches.as_slice() {
            entries.extend(null_groups(branch, dimensions, model));
        }
    }
    let context_branches = inputs
        .contexts
        .iter()
        .flat_map(|context| context.branches.as_slice());
    for branch in inputs.branches.as_slice().iter().chain(context_branches) {
        entries.extend(temporal_joins(branch, model));
    }
    entries.extend(special_queries(inputs.contexts));
    let metrics = planned_metrics(inputs.query, model)?;
    let roots = visit_roots(inputs.branches, &metrics, model)?;
    entries.extend(propagated_policies(roots, plan, model, index.policies()));
    Ok(entries)
}

/// The `E4-8.2` entry of each context query of `contexts`, then the `WIN-6.1` entry of each
/// window query, each in the order of `contexts` (E4-8.8, WIN-6.5, SQJ-6.4).
fn special_queries(contexts: &[ContextBranches<'_>]) -> Vec<ExplanationEntry> {
    let context_queries = contexts
        .iter()
        .filter(|context| !context.context.is_window())
        .map(|context| context_query(context.context));
    let window_queries = contexts
        .iter()
        .filter(|context| context.context.is_window())
        .map(|context| window_query(context.context));
    context_queries.chain(window_queries).collect()
}

/// The `E4-8.2` entry of `context`, at the first context metric that needs it; its reason
/// names the modifier type and the base, never a value (PLN-7.3).
fn context_query(context: &ContextQuery) -> ExplanationEntry {
    ExplanationEntry {
        code: "E4-8.2",
        step: Step::E4,
        subject: Subject::Metric(context.metric().clone()),
        decision: "context query".to_owned(),
        reason: format!(
            "{} of {}: the base is evaluated in its own context query, attached to the result \
             rows by a Lookup",
            context.modifier_type(),
            context.base().as_str()
        ),
    }
}

/// The `WIN-6.1` entry of the window query `window`, at the first window metric that needs
/// it; its reason names the window type, the base and, for `trailing`, `periods` and `grain`,
/// never a value (WIN-6.5, PLN-7.3).
fn window_query(window: &ContextQuery) -> ExplanationEntry {
    ExplanationEntry {
        code: "WIN-6.1",
        step: Step::E4,
        subject: Subject::Metric(window.metric().clone()),
        decision: "window query".to_owned(),
        reason: format!(
            "{} window of {}{}: the base is evaluated in its own window query, each source row \
             repeated for every result period whose window holds it, attached to the result \
             rows by a Lookup",
            window.modifier_type(),
            window.base().as_str(),
            window
                .trailing_extent()
                .map_or_else(String::new, |extent| format!(" over {extent}"))
        ),
    }
}

/// One `E4-4.0e` entry per `Deduplicate` of `plan`, in branch order (E3-4.3).
fn deduplications(plan: &PlanNode) -> Vec<ExplanationEntry> {
    let mut entries = Vec::new();
    for node in plan.distinct_nodes() {
        if let Operation::Deduplicate { input, .. } = node.operation()
            && let Some(home) = home_scan(input)
        {
            entries.push(ExplanationEntry {
                code: "E4-4.0e",
                step: Step::E4,
                subject: Subject::Dataset(home.clone()),
                decision: "deduplication by (group, row identity)".to_owned(),
                reason: "the branch joins other datasets and computes metric components, so a \
                         home row counts once in each group it matches"
                    .to_owned(),
            });
        }
    }
    entries
}

/// The dataset of the home `Scan` under `node`: the first input of each node down to a
/// `Scan`.
fn home_scan(node: &PlanNode) -> Option<&NormalizedName> {
    let mut current = node;
    loop {
        if let Operation::Scan { dataset, .. } = current.operation() {
            return Some(dataset);
        }
        current = current.inputs().into_iter().next()?;
    }
}

/// One `E4-4.1` entry per join instance of `branch` on the path of one of its `dimensions`
/// dimensions, in path order: its `left` join keeps a home row without a visible match, whose
/// dimension values are NULL (E4-4.1).
fn null_groups(branch: &Branch, dimensions: usize, model: &InternalModel) -> Vec<ExplanationEntry> {
    let tree = &branch.join_tree;
    let mut on_dimension_paths: BTreeSet<usize> = BTreeSet::new();
    for position in 0..dimensions {
        let mut current = tree.bound_instance(&QueryElement::Dimension(position));
        while let Some(id) = current {
            on_dimension_paths.insert(id.index());
            current = tree.instance(id).and_then(|instance| instance.parent);
        }
    }
    let mut entries = Vec::new();
    for (index, instance) in tree.instances().iter().enumerate() {
        if !on_dimension_paths.contains(&index) {
            continue;
        }
        let temporal = model
            .relationship(&instance.step.relationship)
            .is_some_and(|relationship| relationship.temporal.is_some());
        let uncovered = if temporal {
            ", and so does a row whose time no version covers (VAL-2.10)"
        } else {
            ""
        };
        entries.push(ExplanationEntry {
            code: "E4-4.1",
            step: Step::E4,
            subject: Subject::Relationship(instance.step.relationship.clone()),
            decision: "the plan can produce a NULL group".to_owned(),
            reason: format!(
                "left join: a row of {} without a visible match in {} falls into the NULL group \
                 of the dimensions read through it{uncovered}",
                instance.step.from.as_str(),
                instance.step.to.as_str()
            ),
        });
    }
    entries
}

/// One `VAL-2.8` entry per join instance of `branch` along a temporal relationship, in path
/// order (VAL-2.24). Its reason names the `from_time` field and the population, never a value.
fn temporal_joins(branch: &Branch, model: &InternalModel) -> Vec<ExplanationEntry> {
    let mut entries = Vec::new();
    for instance in branch.join_tree.instances() {
        let Some(relationship) = model.relationship(&instance.step.relationship) else {
            continue;
        };
        let Some(range) = model.temporal_range(relationship) else {
            continue;
        };
        entries.push(ExplanationEntry {
            code: "VAL-2.8",
            step: Step::E4,
            subject: Subject::Relationship(relationship.name.clone()),
            decision: "temporal join".to_owned(),
            reason: format!(
                "a row of {} matches the versions of {} in population {} that cover its field \
                 {}",
                relationship.from.as_str(),
                relationship.to.as_str(),
                range.population.as_str(),
                range.from_time.as_str()
            ),
        });
    }
    entries
}

/// The part of the reason of an `E4-6.10` entry that names the temporal relationships the
/// visible rows of `roots` follow to `name` (VAL-2.17); empty when they follow none.
fn temporal_followed<'model>(
    roots: &[&'model NormalizedName],
    name: &NormalizedName,
    graph: &PolicyGraph<'model>,
    model: &InternalModel,
) -> String {
    let temporal: BTreeSet<&NormalizedName> = roots
        .iter()
        .flat_map(|root| graph.temporal_towards(root, name, model))
        .collect();
    if temporal.is_empty() {
        return String::new();
    }
    let names: Vec<&str> = temporal.iter().map(|name| name.as_str()).collect();
    format!(
        "; follows the temporal relationships {}, through the versions that cover each row's \
         time",
        names.join(", ")
    )
}

/// Every dataset other than a root that the visible rows of `roots` reach, in the visit order
/// of E4-6.9, each with the roots that reach it, in their order.
fn reached_datasets<'model>(
    roots: Vec<&'model Dataset>,
    model: &'model InternalModel,
    graph: &PolicyGraph<'model>,
) -> Vec<(&'model Dataset, Vec<&'model NormalizedName>)> {
    let mut reached: Vec<(&Dataset, Vec<&NormalizedName>)> = Vec::new();
    let mut positions: BTreeMap<&NormalizedName, usize> = BTreeMap::new();
    for root in roots {
        for dataset in visit_order(root, model, graph).into_iter().skip(1) {
            match positions
                .get(&dataset.name)
                .and_then(|at| reached.get_mut(*at))
            {
                Some((_, roots)) if !roots.contains(&&root.name) => roots.push(&root.name),
                Some(_) => {}
                None => {
                    positions.insert(&dataset.name, reached.len());
                    reached.push((dataset, vec![&root.name]));
                }
            }
        }
    }
    reached
}

/// One `E4-6.10` entry per row policy that the visible rows of `roots` take from another
/// dataset (E4-6.5), in the visit order of E4-6.9: the home datasets, and the population
/// datasets of semi-additive branches, or in a query with a join every relation of `FROM` in the
/// order of SQJ-5.7. Its reason names every such dataset it reaches.
fn propagated_policies(
    roots: Vec<&Dataset>,
    plan: &PlanNode,
    model: &InternalModel,
    policies: &PolicyIndex,
) -> Vec<ExplanationEntry> {
    let mut explained = BTreeMap::new();
    explained_policies(plan, &mut explained);
    let graph = PolicyGraph::new(model, policies);
    let reached = reached_datasets(roots, model, &graph);
    let has_temporal = model
        .parts()
        .relationships
        .iter()
        .any(|relationship| relationship.temporal.is_some());
    let mut entries = Vec::new();
    for (dataset, roots) in reached {
        let name = &dataset.name;
        let policies = explained.get(&dataset.name).copied().unwrap_or_default();
        if policies.is_empty() {
            continue;
        }
        let reached_names: Vec<&str> = roots.iter().map(|root| root.as_str()).collect();
        let followed = if has_temporal {
            temporal_followed(&roots, name, &graph, model)
        } else {
            String::new()
        };
        for policy in policies {
            entries.push(ExplanationEntry {
                code: "E4-6.10",
                step: Step::E4,
                subject: Subject::Policy {
                    dataset: name.clone(),
                    policy: policy.clone(),
                },
                decision: "row policy propagated".to_owned(),
                reason: format!(
                    "a row is visible only if its related rows of {} are visible; reaches {}\
                     {followed}",
                    name.as_str(),
                    reached_names.join(", ")
                ),
            });
        }
    }
    entries
}

/// Adds to `explained`, for the dataset of every `RowPolicy` node of `plan`, the policies its
/// `E4-6.10` entries name (E4-6.13). Every `RowPolicy` of one dataset names the same ones.
fn explained_policies<'plan>(
    plan: &'plan PlanNode,
    explained: &mut BTreeMap<&'plan NormalizedName, &'plan [String]>,
) {
    for node in plan.distinct_nodes() {
        if let Operation::RowPolicy(row_policy) = node.operation() {
            explained
                .entry(row_policy.dataset())
                .or_insert(row_policy.explained());
        }
    }
}
