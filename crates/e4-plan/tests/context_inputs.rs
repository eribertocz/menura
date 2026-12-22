//! The context queries given to `build_plan_with_contexts` must be those of `context_queries`
//! (E4-8.2): a query with a context metric planned without its context query is an internal
//! error.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_contracts::types::common::Grain;
use menura_e4_plan::{InvariantViolation, PlanError};
use menura_model::internal_model::{ContextMetric, ContextModifier, FieldPath};
use support::derived::{changed_model, plan_over};
use support::stitch::{branch, region};
use support::{name, tree};

#[test]
fn e4_8_2_a_context_metric_planned_without_its_context_query_is_an_internal_error() {
    // `SALES_TO_BUDGET` becomes `AGG(SALES_TOTAL)` of the prior year, a context metric.
    let model = changed_model("SALES_TO_BUDGET", |metric| {
        metric.expression = Some(tree("AGG(sales_total)"));
        metric.derived = None;
        if let Some(classification) = metric.classification.as_mut() {
            classification.inputs = vec![name("SALES_TOTAL")];
            classification.home_datasets = vec![name("ORDERS")];
        }
        metric.context = Some(ContextMetric {
            base: name("SALES_TOTAL"),
            modifier: ContextModifier::PriorPeriod {
                time_dimension: FieldPath {
                    dataset: name("ORDERS"),
                    field: name("ORDER_DATE"),
                },
                grain: Grain::Year,
                offset: std::num::NonZeroU64::MIN,
            },
        });
    });

    // `build_plan` passes no context query, while the query reads a context metric.
    let result = plan_over(
        &model,
        vec![branch("ORDERS", &[(0, 0)], true)],
        vec![region()],
        &["SALES_TO_BUDGET"],
    );

    match result {
        Err(PlanError::Invariant { violation, .. }) => {
            assert_eq!(violation, InvariantViolation::UnplannedContextQuery);
        }
        other => panic!("expected an internal error, got {other:?}"),
    }
}
