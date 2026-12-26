//! Stage E5: rewrites the logical plan into an optimized plan.
//!
//! [`optimize`] runs the rewrites of E5-3 in order, each on the output of the previous one, and
//! returns the rewritten plan with the record of every rewrite it applied or rejected
//! (E5-2.2, E5-3.8). The output uses only the nodes of E4-3, so E6 needs no knowledge of which
//! rewrites ran.

#![forbid(unsafe_code)]

mod checked;
mod column_reads;
mod context;
mod evidence;
mod explanation;
mod joined;
mod plan_inputs;
mod plan_path;
mod rebuilt;
mod record;
mod rewrites;

#[cfg(test)]
mod evidence_tests;
#[cfg(test)]
mod explanation_tests;
#[cfg(test)]
mod inner_joins_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use record::{NodePath, RewriteOutcome, RewriteRecord, RewriteRule, RewriteSubject};

use menura_contracts::types::catalog::{CatalogSchemaDocument, CatalogStateDocument};
use menura_model::explanation::ExplanationEntry;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::PlanNode;

use crate::context::RewriteContext;
use crate::evidence::Evidence;
use crate::rewrites::PIPELINE;

/// The output of E5: the optimized plan and the records of its rewrites (E5-2.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizedPlan {
    plan: PlanNode,
    records: Vec<RewriteRecord>,
    explanation: Vec<ExplanationEntry>,
}

impl OptimizedPlan {
    /// The optimized plan: a tree of E4-3 nodes, equivalent to the input plan (E5-1).
    #[must_use]
    pub fn plan(&self) -> &PlanNode {
        &self.plan
    }

    /// Every rewrite applied, and every rewrite considered and rejected, in the order E5
    /// considered them (E5-3.8, E5-4.4).
    #[must_use]
    pub fn records(&self) -> &[RewriteRecord] {
        &self.records
    }

    /// Whether the plan reads a summary, and so requires the authorized executor: summaries are
    /// `access: internal`, and only that executor's identity may read their relations (E5-4
    /// step 5, SUM-4.2). It holds when a record shows a summary used (E5-3.5).
    #[must_use]
    pub fn requires_authorized_executor(&self) -> bool {
        self.records.iter().any(|record| {
            record.rule == RewriteRule::UseSummary && record.outcome == RewriteOutcome::Applied
        })
    }

    /// The E5 entries of the explanation (E5-2.2, PLN-7.3): one per record, with `decision`
    /// `applied` or `rejected` (E5-3.8), then one `E5-4` entry per summary used, whose
    /// `decision` is `requires authorized executor` (E5-4 step 5).
    #[must_use]
    pub fn explanation(&self) -> &[ExplanationEntry] {
        &self.explanation
    }

    /// The optimized plan, without the records.
    #[must_use]
    pub fn into_plan(self) -> PlanNode {
        self.plan
    }
}

/// Rewrites `plan`, the logical plan E4 built for `query`, into an equivalent plan that is
/// cheaper to run (E5-1), using the evidence of the catalog `state` (CAT-7.3).
///
/// `state` is the admitted catalog state, or `None` when there is none or the handle ignored
/// it: E5 then applies only the rewrites that need no evidence (E5-2.1, CHK-4.1). The output
/// depends only on the content of the inputs, never on the order of their keys (E5-2.3).
///
/// E5 never fails: a rewrite that cannot be proven safe is not applied, and its record says
/// which condition failed (E5-3.8).
#[must_use]
pub fn optimize(
    plan: &PlanNode,
    query: &BoundQuery,
    model: &InternalModel,
    schema: &CatalogSchemaDocument,
    state: Option<&CatalogStateDocument>,
) -> OptimizedPlan {
    let context = RewriteContext {
        query,
        model,
        schema,
        evidence: Evidence::new(model, state),
    };
    optimized(plan, &context, true)
}

/// [`optimize`] without E5-3.5: no branch of `plan` is given a summary. Used for the rows an
/// ordinary aggregate reads, the raw branch of a block, because a summary row stands for
/// several base rows that an ordinary aggregate counts one by one (SQN-7.1).
#[must_use]
pub fn optimize_without_summaries(
    plan: &PlanNode,
    query: &BoundQuery,
    model: &InternalModel,
    schema: &CatalogSchemaDocument,
    state: Option<&CatalogStateDocument>,
) -> OptimizedPlan {
    let context = RewriteContext {
        query,
        model,
        schema,
        evidence: Evidence::new(model, state),
    };
    optimized(plan, &context, false)
}

/// The rewrites of E5-3 applied to `plan` in `context`, E5-3.5 only when `summaries` holds.
fn optimized(plan: &PlanNode, context: &RewriteContext<'_>, summaries: bool) -> OptimizedPlan {
    if let Some(joins) = context.query.joins() {
        let optimized = joined::optimize_joined(plan, context, joins, summaries);
        return OptimizedPlan {
            plan: optimized.plan,
            records: optimized.records,
            explanation: optimized.explanation,
        };
    }
    let mut records = Vec::new();
    let mut explanation = Vec::new();
    // Each rewrite and the explanation of its records borrow its input plan: `None` stands for
    // `plan` itself, so the plan is copied once at most, when no rewrite changes it.
    let rewritten = PIPELINE
        .iter()
        .filter(|(rule, _)| summaries || *rule != RewriteRule::UseSummary)
        .fold(None, |current: Option<PlanNode>, (_, rewrite)| {
            let input = current.as_ref().unwrap_or(plan);
            let first = records.len();
            let output = rewrite(input, context, &mut records);
            explanation.extend(explanation::rewrite_entries(
                records.get(first..).unwrap_or_default(),
                input,
            ));
            output.or(current)
        });
    let plan = rewritten.unwrap_or_else(|| plan.clone());
    explanation.extend(explanation::authorized_executor_entries(&records));
    OptimizedPlan {
        plan,
        records,
        explanation,
    }
}
