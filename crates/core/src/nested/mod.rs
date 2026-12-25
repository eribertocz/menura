//! The stages of a SQL-form query with nested queries (SQN): E2 prepares every block as a
//! tree without nesting; each block is then bound, planned and optimized on its own, its nested
//! queries first, and the plan of each nested query replaces the `Scan` of its virtual dataset
//! once its reader is optimized, so that no rewrite crosses a block boundary (SQN-7.1).

mod blocks;
mod lineage;
mod lookup_entries;
mod set_operations;
mod virtual_datasets;
mod windowed;

use menura_contracts::types::compiled_plan::{CompiledPlanDocument, Diagnostic};
use menura_e2_bind::{prepare_nested, reads_constant_columns, reads_ordinary_aggregates};
use menura_representations::query_tree::QueryTree;
use menura_security::AdmittedSecurityContext;

use crate::compile::Trace;
use crate::compile_options::CompileOptions;
use crate::dialect_sql::{QuerySources, query_sql};
use crate::explanation::assemble;
use crate::handle::Handle;
use crate::lineage::{ApplicableSets, LineageInputs, row_policies};
use crate::plan_document::{PlanOutputs, plan_document};
use crate::stop::{Stop, bind_stop};
use blocks::compile_block;
use lineage::with_nested_inputs;

/// Whether `tree` is compiled by this module: a SQL-form query with nested queries, `HAVING`
/// or hidden `ORDER BY` terms, ordinary aggregates (SQN-4.1), a constant column (SQN-4.2), or
/// without aggregation (SQN-1.3).
pub(crate) fn is_nested(tree: &QueryTree) -> bool {
    tree.nesting().is_some()
        || (tree.relation().is_some()
            && (tree.columns().metrics().next().is_none()
                || reads_ordinary_aggregates(tree)
                || reads_constant_columns(tree)))
}

/// Compiles `tree`, a query [`is_nested`] accepts, for the user of `context` over the model of
/// `handle`, adding the warnings to `warnings` and what the audit record needs to `trace`, and
/// builds the plan.
///
/// # Errors
///
/// The first error of E2 to E6, block by block in query order (SQN-3.1): the CTEs in text
/// order, then the top-level query, each nested query before the block that reads it.
pub(crate) fn compile_nested(
    handle: &Handle,
    tree: &QueryTree,
    context: &AdmittedSecurityContext,
    options: &CompileOptions,
    warnings: &mut Vec<Diagnostic>,
    trace: &mut Trace,
) -> Result<CompiledPlanDocument, Stop> {
    let model = handle.model();
    let query =
        prepare_nested(tree, model, handle.authorization_index(), context).map_err(bind_stop)?;
    for cte in &query.ctes {
        compile_block(handle, cte, ("", true), context, trace)?;
    }
    let top = compile_block(handle, &query.top, ("", true), context, trace)?;
    let applicable = ApplicableSets::of(&top.planned);
    let sources = QuerySources::of(handle);
    let generated = query_sql(
        options.dialect,
        &top.optimized,
        sources,
        &top.bound,
        context,
    )?;
    let lineage_inputs = LineageInputs {
        model,
        catalog: handle.catalog_schema(),
        catalog_index: handle.catalog_index(),
        applicable: &applicable,
    };
    if options.audit {
        trace.row_policies = row_policies(&top.optimized, lineage_inputs)?;
    }
    let mut document = plan_document(
        handle,
        &top.optimized,
        &top.bound,
        generated,
        context,
        options,
        PlanOutputs {
            explanation: assemble(&trace.entries, &trace.rankings),
            warnings: std::mem::take(warnings),
            applicable,
        },
    )?;
    document.lineage = with_nested_inputs(handle, &top, document.lineage)?;
    Ok(document)
}
