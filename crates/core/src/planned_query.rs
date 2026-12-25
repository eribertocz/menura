//! E3 to E5 of a bound query, with the check of E5-6.1 between E5 and E6: once for a query
//! without grouping sets, once per grouping set for a query with them (SQG-4.2, SQG-5).

use menura_contracts::types::compiled_plan::{Diagnostic, DiagnosticLocation, InputDocument};
use menura_e4_plan::{PlannedSet, check_result_names, grouping_set_query, grouping_sets_plan};
use menura_e5_optimize::{OptimizedPlan, optimize, optimize_without_summaries};
use menura_model::explanation::ExplanationEntry;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::grouping::{GroupingSet, GroupingSets};
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use crate::compile::Trace;
use crate::handle::Handle;
use crate::planning::logical_plan;
use crate::policy_check::checked_generation;
use crate::stop::{Stop, plan_stop};

/// The plans of a bound query: the plan E4 built and the output of E5.
pub(crate) enum PlannedQuery {
    /// A query without grouping sets: its plan and E5's output, not yet checked.
    Single {
        /// The plan E4 built.
        planned: PlanNode,
        /// The output of E5.
        optimized: OptimizedPlan,
    },
    /// A query with grouping sets: the plans of its sets combined (SQG-5.1), each set's E5
    /// output already checked against its E4 plan (E5-6.1).
    Grouped {
        /// The plans E4 built for the sets, combined.
        planned: PlanNode,
        /// The outputs of E5 for the sets, combined.
        optimized: PlanNode,
    },
}

impl PlannedQuery {
    /// The plan E4 built.
    pub(crate) fn planned(&self) -> &PlanNode {
        match self {
            Self::Single { planned, .. } | Self::Grouped { planned, .. } => planned,
        }
    }

    /// The final plan, the output of E5.
    pub(crate) fn optimized(&self) -> &PlanNode {
        match self {
            Self::Single { optimized, .. } => optimized.plan(),
            Self::Grouped { optimized, .. } => optimized,
        }
    }

    /// Runs `generate`, stage E6, once every output of E5 passes the check of E5-6.1 (E5-6.2).
    ///
    /// # Errors
    ///
    /// The `E_INTERNAL` stop of stage `E5` when the check fails; otherwise the error of
    /// `generate`.
    pub(crate) fn checked<T>(
        &self,
        model: &InternalModel,
        generate: impl FnOnce() -> Result<T, Stop>,
    ) -> Result<T, Stop> {
        match self {
            Self::Single { planned, optimized } => {
                checked_generation(planned, optimized, model, generate)
            }
            Self::Grouped { .. } => generate(),
        }
    }
}

/// E3, E4 and E5 of `bound` (E4-2, E5-2), adding their explanation entries to `trace`; E5
/// gives its branches a summary only when `summaries` holds (SQN-7.1).
///
/// # Errors
///
/// The first error of E3 or E4 of the query, or, with grouping sets, of the query of the first
/// grouping set that has one (SQG-4.2); the `E_INTERNAL` stop of `E5` when the output of E5 for
/// a grouping set fails the check of E5-6.1.
pub(crate) fn planned_query(
    handle: &Handle,
    bound: &BoundQuery,
    (context, summaries): (&AdmittedSecurityContext, bool),
    trace: &mut Trace,
) -> Result<PlannedQuery, Stop> {
    let Some(grouping) = bound.grouping() else {
        let planned = logical_plan(handle, bound, context, trace)?;
        let optimized = optimized(handle, &planned, (bound, summaries));
        trace.entries.extend_from_slice(optimized.explanation());
        return Ok(PlannedQuery::Single { planned, optimized });
    };
    // Row 17a runs on the whole query: the query of a set has no grouping output (SQG-9.3).
    check_result_names(bound).map_err(|error| plan_stop(&error))?;
    let mut plans = Vec::with_capacity(grouping.sets().len());
    for (index, set) in grouping.sets().iter().enumerate() {
        match set_plans(handle, bound, set, (context, summaries)) {
            Ok((planned, optimized, entries)) => {
                for entry in entries {
                    if !trace.entries.contains(&entry) {
                        trace.entries.push(entry);
                    }
                }
                plans.push((planned, optimized));
            }
            Err(stop) => {
                return Err(set_error(
                    handle,
                    (bound, grouping, index),
                    (context, summaries),
                    stop,
                ));
            }
        }
    }
    let combine = |pick: fn(&(PlanNode, PlanNode)) -> &PlanNode| {
        let planned: Vec<PlannedSet<'_>> = grouping
            .sets()
            .iter()
            .zip(&plans)
            .map(|(set, plans)| PlannedSet {
                set,
                plan: pick(plans),
            })
            .collect();
        grouping_sets_plan(bound, &planned).map_err(|error| plan_stop(&error))
    };
    Ok(PlannedQuery::Grouped {
        planned: combine(|(planned, _)| planned)?,
        optimized: combine(|(_, optimized)| optimized)?,
    })
}

/// The output of E5 for `planned`, the plan E4 built for `bound`, with summaries when
/// `summaries` holds.
fn optimized(
    handle: &Handle,
    planned: &PlanNode,
    (bound, summaries): (&BoundQuery, bool),
) -> OptimizedPlan {
    let optimize = if summaries {
        optimize
    } else {
        optimize_without_summaries
    };
    optimize(
        planned,
        bound,
        handle.model(),
        handle.catalog_schema(),
        handle.catalog_state(),
    )
}

/// The plan E4 built for the query of `set` (SQG-1.2), the output of E5 for it, checked
/// (E5-6.1), and the explanation entries of E3, E4 and E5 for it, in order (SQG-6.2).
fn set_plans(
    handle: &Handle,
    bound: &BoundQuery,
    set: &GroupingSet,
    (context, summaries): (&AdmittedSecurityContext, bool),
) -> Result<(PlanNode, PlanNode, Vec<ExplanationEntry>), Stop> {
    let query = grouping_set_query(bound, set);
    let mut trace = Trace {
        authorization: Vec::new(),
        entries: Vec::new(),
        rankings: Vec::new(),
        row_policies: Vec::new(),
    };
    let planned = logical_plan(handle, &query, context, &mut trace)?;
    let optimized = optimized(handle, &planned, (&query, summaries));
    trace.entries.extend_from_slice(optimized.explanation());
    checked_generation(&planned, &optimized, handle.model(), || Ok(()))?;
    Ok((planned, optimized.plan().clone(), trace.entries))
}

/// The error `stop` of the query of the set at `index` of `grouping`, the first that has one
/// (SQG-4.2): its message names the set by its keys as the query writes them, unless the query
/// of every set has the same error, which then does not depend on the keys and is reported as
/// it is for the first set.
fn set_error(
    handle: &Handle,
    (bound, grouping, index): (&BoundQuery, &GroupingSets, usize),
    planning: (&AdmittedSecurityContext, bool),
    stop: Stop,
) -> Stop {
    let Stop::Error(mut diagnostic) = stop else {
        return stop;
    };
    let sets = grouping.sets();
    let same_for_every_set = index == 0
        && sets.iter().skip(1).all(|set| {
            matches!(set_plans(handle, bound, set, planning),
                Err(Stop::Error(other)) if other == diagnostic)
        });
    if !same_for_every_set && let Some(set) = sets.get(index) {
        name_set(&mut diagnostic, grouping, set);
    }
    Stop::Error(diagnostic)
}

/// `diagnostic` of the query of `set` of `grouping`, its message naming the set as the query
/// writes it: by its keys in the SQL form (SQG-4.2), or by its output names in the wide-table
/// form, located at `grouping_sets` (SQG-9.7).
fn name_set(diagnostic: &mut Diagnostic, grouping: &GroupingSets, set: &GroupingSet) {
    let Some(origin) = grouping.extension_origin() else {
        diagnostic.message = format!(
            "{} (in the grouping set {} of GROUP BY)",
            diagnostic.message,
            set.written()
        );
        return;
    };
    diagnostic.message = format!(
        "{} (in the grouping set {} of `grouping_sets`)",
        diagnostic.message,
        set.written()
    );
    diagnostic.location = Some(DiagnosticLocation::new(
        InputDocument::Query,
        origin.pointer(),
    ));
}
