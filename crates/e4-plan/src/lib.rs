//! Stage E4: builds the logical plan (E4-1, E4-2).
//!
//! In the 0.4.0 track [`build_plan`] builds the plan of each branch: `Scan` of the home
//! dataset, which reads its visible rows (the row-policy `Filter`, then one `SemiJoin` per
//! relationship that propagation follows, E4-6.5), one left `Join` per join instance, whose
//! `Scan` reads the visible rows of its dataset the same way (E4-6.5c), the query-filter
//! `Filter`, `Deduplicate` when the branch joins and has metric components, and `Aggregate`
//! (E4-4). Two or more branches are combined by a `Stitch` (E4-5). Then come `Project`,
//! `Sort` and `Limit` (E4-9). A derived metric is expanded into the components of its inputs,
//! and its formula is computed in the final `Project` over them (DER-4.1). A context metric
//! reads its base at the result rows (E4-8.1) and in its own context query, planned like a
//! query and attached by a `Lookup` after the `Stitch` (E4-8.2, E4-8.7): [`context_queries`]
//! gives the context queries, and [`build_plan_with_contexts`] plans them with their branches.
//! The branches of a `period_to_date` context query repeat their rows with a `ToDate`
//! (E4-8.5); those of a `prior_period` one read the shifted `date_range`, and their `Lookup`
//! matches the shifted time key (E4-8.4). A window metric is planned the same way, with a
//! window query whose branches repeat their rows with a `Window` over the periods of the
//! result rows (WIN-6.1 to WIN-6.3). A query with `rankings` gets a `Rank` node after its
//! `Project`, and a `Filter` of its `keep` values, before `Sort` and `Limit` (RNK-6.1).
//!
//! The plan follows the conventions shared with E6 (issue #251, E6-4.12): the home `Scan`
//! projects fields of its dataset by normalized name, and the source columns a dataset
//! metric reads under a prefix that no field name of the dataset starts with (issue #264);
//! the `Scan` of a join instance projects its fields under the prefix of the instance; every
//! other node reads the columns of its input by unqualified reference; the query-filter
//! `Filter` comes from the query, and the row-policy `Filter`, the `Join`, `Deduplicate` and
//! `Aggregate` nodes and the final `Project` come from the model, so their literals are model
//! constants.

#![forbid(unsafe_code)]

mod columns;
mod context;
mod context_time;
mod coverage;
mod cycles;
mod derived_inputs;
mod dimensions;
mod error;
mod expansion;
mod explanation;
mod followed;
mod grouping_sets;
mod inline_output;
mod instance_reads;
mod joined;
mod joins;
mod layout;
mod lookup;
mod metrics;
pub mod nested;
mod nodes;
mod output;
mod plan_index;
mod policy;
mod policy_visits;
mod population;
mod query_filter;
mod query_policies;
mod query_rows;
mod rank;
mod rank_explanation;
mod result_naming;
mod rewrite;
mod rows;
mod scan;
mod semi_additive;
mod slice;
mod snapshot_grain;
mod stitch;
mod to_date;
mod typing;
mod visibility;
mod visible_parts;
mod window;

pub use context::{ContextBranches, ContextQuery};
pub use error::{InvariantViolation, PlanError};
pub use explanation::{explanation, explanation_with_contexts};
pub use grouping_sets::{PlannedSet, grouping_set_query, grouping_sets_plan};
pub use plan_index::PlanIndex;
pub use population::{PopulationRequest, plan_population};
pub use rank_explanation::ranking_explanation;
pub use result_naming::check_result_names;

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::PlanNode;
use menura_representations::origin::Origin;
use menura_representations::paths::Branches;
use menura_security::AdmittedSecurityContext;

use crate::metrics::MetricOutput;
use crate::query_rows::{ContextShape, RowSources, query_rows};
use crate::visibility::SharedVisibleRows;
use crate::window::WindowKeys;

/// Builds the logical plan of `query` from its `branches`, for the user of `security`, over
/// `model` and the admitted `catalog` schema, which gives the type of every source column a
/// dataset metric reads (E4-2, CAT-4). The query has no context metric; a query with one is
/// planned by [`build_plan_with_contexts`].
///
/// # Errors
///
/// As [`build_plan_with_contexts`].
pub fn build_plan(
    branches: &Branches,
    query: &BoundQuery,
    security: &AdmittedSecurityContext,
    model: &InternalModel,
    catalog: &CatalogSchemaDocument,
) -> Result<PlanNode, PlanError> {
    build_plan_with_contexts(
        &PlanInputs {
            branches,
            query,
            contexts: &[],
        },
        security,
        model,
        &PlanIndex::new(model),
        catalog,
    )
}

/// The context queries of `query`, in the order of E4-8.8, each shared by the context metrics
/// with the same base and normalized modifier (E4-8.2). The caller resolves the branches of
/// each with E3 and passes them to [`build_plan_with_contexts`].
///
/// # Errors
///
/// [`PlanError::Invariant`] for a metric that [`build_plan_with_contexts`] rejects the same way.
pub fn context_queries(
    query: &BoundQuery,
    model: &InternalModel,
) -> Result<Vec<ContextQuery>, PlanError> {
    metrics::planned_metrics_with_contexts(query, model).map(|(_, contexts)| contexts)
}

/// What a plan is built from: the bound query, its branches, and its context queries with
/// their branches, in the order [`context_queries`] gives them.
#[derive(Debug, Clone, Copy)]
pub struct PlanInputs<'input> {
    /// The branches of the query (E3-4).
    pub branches: &'input Branches,
    /// The bound query.
    pub query: &'input BoundQuery,
    /// Its context queries, with their branches.
    pub contexts: &'input [ContextBranches<'input>],
}

/// Builds the logical plan of the query of `inputs`, for the user of `security`, over `model`,
/// whose per-model index is `index` ([`PlanIndex::new`] of `model`, built once per model),
/// and the admitted `catalog` schema (E4-2, CAT-4). The rows of the query and of each context
/// query are planned alike (E4-4, E4-5, E4-8.2); one `Lookup` per context query, in order,
/// attaches its components to the result rows (E4-8.7), before the metric values are computed.
///
/// # Errors
///
/// [`PlanError::NameCollision`] (`E_NAME_COLLISION`, E2-5 row 17a, [`check_result_names`])
/// under the JSON result binding, before every other check; then
/// [`PlanError::MissingAttribute`] (`ESEC-02`, E2-5 row 18) when an applicable row policy
/// needs an attribute `security` does not provide; then [`PlanError::MissingReferenceTime`]
/// (`EQRY-03`, E4-6.9b) when an applicable row policy reads the current date or time and the
/// query has no `reference_time`; then [`PlanError::MissingTimeKey`] (`E4-02`, E4-8.6) when a
/// `period_to_date` needs a time key the query does not have; then
/// [`PlanError::MissingWindowKey`] (`E4-04`, WIN-5.2, WIN-5.4) when a window metric needs a
/// time key the query does not have, after every other check of E2-5 rows 18 and 19;
/// [`PlanError::Invariant`] for an input that the stages before E4 never produce, context
/// queries other than those of [`context_queries`], or an input that needs a later part of E4.
pub fn build_plan_with_contexts(
    inputs: &PlanInputs<'_>,
    security: &AdmittedSecurityContext,
    model: &InternalModel,
    index: &PlanIndex,
    catalog: &CatalogSchemaDocument,
) -> Result<PlanNode, PlanError> {
    let PlanInputs {
        branches,
        query,
        contexts,
    } = *inputs;
    check_result_names(query)?;
    let first = slice::first_branch(branches)?;
    let (metrics, expected) = metrics::planned_metrics_with_contexts(query, model)?;
    check_contexts(contexts, &expected)?;
    let outputs = metrics::metric_outputs(branches, &metrics)?;
    let home_origin = Origin::Model(slice::home_dataset(first, model)?.location.clone());
    let project_origin =
        metrics::first_metric_location(&metrics).map_or(home_origin, Origin::Model);
    let shared = SharedVisibleRows::default();
    let sources = RowSources {
        security,
        model,
        index,
        catalog,
        shared: &shared,
    };
    let rows = rows_of(
        branches,
        query,
        &metrics,
        &sources,
        &project_origin,
        ContextShape::default(),
    )?;
    let rows = attach_contexts(rows, contexts, &sources)?;
    let with_inputs =
        derived_inputs::compute_inputs(rows, &metrics::input_columns(&metrics), &project_origin)?;
    let projected = project_outputs(query, with_inputs, outputs, project_origin)?;
    let ranked = rank::rank(query, projected)?;
    output::order_and_limit(query, ranked)
}

/// The `Project` of the outputs of `query` over `rows`: that of its first inline metric, when it
/// has one, at the origin of that metric.
fn project_outputs(
    query: &BoundQuery,
    rows: PlanNode,
    outputs: Vec<MetricOutput>,
    project_origin: Origin,
) -> Result<PlanNode, PlanError> {
    match inline_output::first_inline_metric(query) {
        Some(inline) => inline_output::project(
            query,
            rows,
            outputs,
            &project_origin,
            Origin::Query(inline.clone()),
        ),
        None => output::project(query, rows, outputs, project_origin),
    }
}

/// Fails unless `contexts` are the context queries `expected`, in order, their `paths` aside:
/// the caller takes out the entries a context query does not use (E4-8.2).
fn check_contexts(
    contexts: &[ContextBranches<'_>],
    expected: &[ContextQuery],
) -> Result<(), PlanError> {
    let same = contexts.len() == expected.len()
        && contexts
            .iter()
            .zip(expected)
            .all(|(given, expected)| given.context.is_same_context(expected));
    if same {
        Ok(())
    } else {
        Err(PlanError::invariant(
            InvariantViolation::UnplannedContextQuery,
            &slice::query_root(),
        ))
    }
}

/// `rows`, the result rows, with the components of each of `contexts` attached by its `Lookup`,
/// in order (E4-8.7). A window query without its time key is `E4-04` at the first query metric
/// that needs one, reported only after every other context query is planned, so that the
/// errors of E2-5 rows 18 and 19 that come before it are reported first (WIN-5.2, WIN-5.4).
fn attach_contexts(
    rows: PlanNode,
    contexts: &[ContextBranches<'_>],
    sources: &RowSources<'_>,
) -> Result<PlanNode, PlanError> {
    let result = rows.clone();
    let mut attached = rows;
    let mut missing_window = None;
    for (position, context) in contexts.iter().enumerate() {
        if let Err(location) = context.context.window() {
            check_context_policies(context, sources)?;
            missing_window.get_or_insert_with(|| location.clone());
            continue;
        }
        attached = context_lookup(attached, position, context, sources, &result)?;
    }
    match missing_window {
        Some(location) => Err(PlanError::MissingWindowKey(location)),
        None => Ok(attached),
    }
}

/// Checks the row policies of the context query of `context` (E2-5 row 18), which a missing
/// time key does not skip.
fn check_context_policies(
    context: &ContextBranches<'_>,
    sources: &RowSources<'_>,
) -> Result<(), PlanError> {
    let query = context.context.query();
    let metrics = metrics::planned_metrics(query, sources.model)?;
    let has_reference_time = query.time().reference_time.is_some();
    if let Some(joins) = query.joins() {
        return joined::check_joined_policies(
            context.branches,
            joins,
            sources.model,
            sources.index.policies(),
            sources.security,
            has_reference_time,
        )
        .map(|_| ());
    }
    query_policies::check_query_policies(
        context.branches,
        &metrics,
        sources.model,
        sources.index.policies(),
        sources.security,
        has_reference_time,
    )
}

/// `rows` with the components of the context query at `position` attached by its `Lookup`
/// (E4-8.2, E4-8.7): the context query is planned like a query, with its own branches. A
/// `period_to_date` without its time key is `E4-02`, after the row policies of the context
/// query are checked (E2-5 rows 18 and 19). The branches of a window query read their periods
/// from `result`, the result rows before any `Lookup` (WIN-6.3).
fn context_lookup(
    rows: PlanNode,
    position: usize,
    context: &ContextBranches<'_>,
    sources: &RowSources<'_>,
    result: &PlanNode,
) -> Result<PlanNode, PlanError> {
    let query = context.context.query();
    let metrics = metrics::planned_metrics(query, sources.model)?;
    let to_date = match context.context.to_date() {
        Ok(to_date) => to_date,
        Err(location) => {
            check_context_policies(context, sources)?;
            return Err(PlanError::MissingTimeKey(location.clone()));
        }
    };
    let window = match context.context.window() {
        Ok(window) => window.map(|plan| WindowKeys { plan, result }),
        Err(location) => return Err(PlanError::MissingWindowKey(location.clone())),
    };
    let first = slice::first_branch(context.branches)?;
    let home_origin = Origin::Model(slice::home_dataset(first, sources.model)?.location.clone());
    let stitch_origin = metrics::first_metric_location(&metrics).map_or(home_origin, Origin::Model);
    let shape = ContextShape {
        to_date,
        range_shift: context.context.range_shift(),
        window,
    };
    let value = rows_of(
        context.branches,
        query,
        &metrics,
        sources,
        &stitch_origin,
        shape,
    )?;
    lookup::lookup(rows, value, position, context.context)
}

/// The rows of `query`, whose branches are `branches`, up to its `Stitch` or its one branch:
/// those of a query with a join (SQJ-5) or of a query without one (E4-4, E4-5), the step of a
/// context or window query given by `shape`.
fn rows_of(
    branches: &Branches,
    query: &BoundQuery,
    metrics: &[metrics::PlannedMetric<'_>],
    sources: &RowSources<'_>,
    origin: &Origin,
    shape: ContextShape<'_>,
) -> Result<PlanNode, PlanError> {
    match query.joins() {
        Some(joins) => joined::joined_rows(branches, query, joins, metrics, sources, origin, shape),
        None => query_rows(branches, query, metrics, sources, origin, shape),
    }
}
