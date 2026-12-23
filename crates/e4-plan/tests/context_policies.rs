//! The row policies of a context query are checked on its own branches even when its window
//! has no time key (E2-5 row 18 before `E4-04`, WIN-5.2): a missing time key does not skip
//! them.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_e4_plan::{
    ContextBranches, PlanError, PlanIndex, PlanInputs, build_plan_with_contexts, context_queries,
};
use menura_model::internal_model::{FieldPath, InternalModel, WindowFrame, WindowMetric};
use menura_representations::bound_query::BoundQueryParts;
use menura_representations::paths::{Branch, BranchKind, Branches, ComponentKey, JoinTree};
use support::{
    branches, catalog, metric, metric_reference, metrics, model_with, name, orders, policy, query,
    user,
};

/// `ORDERS`, governed by a policy on the `team` attribute; `LEDGER`, a copy of it without
/// policies, counted by `LEDGER_COUNT`; and `RUNNING_COUNT`, the running `LEDGER_COUNT`.
fn model() -> InternalModel {
    let governed = orders(vec![policy(
        "team_scope",
        "team = USER_ATTRIBUTE('team')",
        None,
        None,
    )]);
    let mut ledger = orders(Vec::new());
    ledger.name = name("LEDGER");
    ledger.source = "main.ledger".to_owned();
    let mut counted = metric(
        "LEDGER_COUNT",
        "COUNT(*)",
        menura_expressions::typing::big_integer(),
    );
    if let Some(classification) = counted.classification.as_mut() {
        classification.home_datasets = vec![name("LEDGER")];
        for component in &mut classification.components {
            component.home_dataset = name("LEDGER");
        }
    }
    let mut running = metric(
        "RUNNING_COUNT",
        "AGG(ledger_count)",
        menura_expressions::typing::big_integer(),
    );
    if let Some(classification) = running.classification.as_mut() {
        classification.components.clear();
        classification.inputs = vec![name("LEDGER_COUNT")];
        classification.home_datasets = vec![name("LEDGER")];
    }
    running.window = Some(WindowMetric {
        base: name("LEDGER_COUNT"),
        time_dimension: FieldPath {
            dataset: name("ORDERS"),
            field: name("ORDER_DATE"),
        },
        frame: WindowFrame::Cumulative,
    });
    let mut all_metrics = metrics();
    all_metrics.push(counted);
    all_metrics.push(running);
    all_metrics.sort_by(|first, second| first.name.cmp(&second.name));
    model_with(vec![ledger, governed], all_metrics)
}

#[test]
fn e2_5_row_18_the_policies_of_a_context_query_without_its_time_key_are_checked_first() {
    let model = model();
    // No dimension, so the window has no time key (WIN-5.2).
    let bound = query(
        Vec::new(),
        vec![metric_reference("RUNNING_COUNT", 0)],
        BoundQueryParts::default(),
    );
    let contexts = context_queries(&bound, &model).expect("one context query");
    assert_eq!(contexts.len(), 1);
    // The query reads only `LEDGER`, which no policy governs. Its context query is given a
    // branch over `ORDERS`, whose policy needs `team`, which the user does not have: the check
    // reads the context query's own branches.
    let own = Branches::new(vec![Branch {
        home: name("LEDGER"),
        kind: BranchKind::Plain,
        components: vec![ComponentKey {
            metric: 0,
            component: 0,
        }],
        join_tree: JoinTree::default(),
    }])
    .expect("one branch");
    let context_branches = branches(&[1]);
    let with_branches = [ContextBranches {
        context: &contexts[0],
        branches: &context_branches,
    }];
    let inputs = PlanInputs {
        branches: &own,
        query: &bound,
        contexts: &with_branches,
    };

    let result = build_plan_with_contexts(
        &inputs,
        &user("[]", "{}"),
        &model,
        &PlanIndex::new(&model),
        &catalog(),
    );

    assert!(
        matches!(result, Err(PlanError::MissingAttribute(_))),
        "{result:?}"
    );
}
