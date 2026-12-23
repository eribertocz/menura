//! The logical plan of a bound query (E3, E4): the branches of the query and of its context
//! queries, then the plan built from them, with their explanation entries.

use menura_e3_paths::{PathCode, PathError, resolve_paths};
use menura_e4_plan::{
    ContextBranches, ContextQuery, PlanInputs, build_plan_with_contexts, check_result_names,
    context_queries, ranking_explanation,
};
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::PlanNode;
use menura_representations::paths::Branches;
use menura_security::AdmittedSecurityContext;

use crate::compile::Trace;
use crate::handle::Handle;
use crate::stop::{Stop, path_stop, plan_stop};

/// The logical plan of `bound` (E3, E4): the branches of the query and of each of its context
/// queries (E4-8.2), then the plan built from them, adding the explanation entries of E3 and
/// E4 to `trace`.
pub(crate) fn logical_plan(
    handle: &Handle,
    bound: &BoundQuery,
    context: &AdmittedSecurityContext,
    trace: &mut Trace,
) -> Result<PlanNode, Stop> {
    let model = handle.model();
    let branches = resolve_paths(bound, model).map_err(|error| path_stop(&error))?;
    trace
        .entries
        .extend(menura_e3_paths::explanation(bound, &branches));
    check_result_names(bound).map_err(|error| plan_stop(&error))?;
    let mut context_queries = context_queries(bound, model).map_err(|error| plan_stop(&error))?;
    let context_branches = context_queries
        .iter_mut()
        .map(|context| context_paths(context, model))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| path_stop(&error))?;
    let contexts: Vec<ContextBranches<'_>> = context_queries
        .iter()
        .zip(&context_branches)
        .map(|(context, branches)| ContextBranches { context, branches })
        .collect();
    let inputs = PlanInputs {
        branches: &branches,
        query: bound,
        contexts: &contexts,
    };
    let index = handle.plan_index();
    let plan = build_plan_with_contexts(&inputs, context, model, index, handle.catalog_schema())
        .map_err(|error| plan_stop(&error))?;
    trace.entries.extend(
        menura_e4_plan::explanation_with_contexts(&plan, &inputs, model, index)
            .map_err(|error| plan_stop(&error))?,
    );
    trace.rankings = ranking_explanation(bound);
    Ok(plan)
}

/// The branches of the context query `context` (E3). It keeps only the query's `paths`
/// entries that its own branches use (E4-8.2): each entry E3 reports unused (`E3-01`) is taken
/// out, and the branches are resolved again.
fn context_paths(context: &mut ContextQuery, model: &InternalModel) -> Result<Branches, PathError> {
    loop {
        match resolve_paths(context.query(), model) {
            Err(PathError::Diagnostic(diagnostic))
                if diagnostic.code == PathCode::UnusedPathEntry
                    && context.without_path(&diagnostic.location) => {}
            resolved => return resolved,
        }
    }
}
