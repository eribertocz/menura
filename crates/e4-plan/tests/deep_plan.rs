//! A plan at the deepest level the specification measures: the visible rows of a chain as long
//! as the chain of M(10) in the model-size sweep (R8), 1,960 datasets, with a row policy only
//! on its last dataset, so the visible rows of the home dataset nest one `SemiJoin` per
//! relationship of the chain (E4-6.5, E4-6.5c). E4 plans them, and the walk towards the
//! temporal relationships they follow (VAL-2.17), with an explicit stack, so the depth of the
//! plan never exhausts the thread stack (R13).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_contracts::types::common::LogicalType;
use menura_e4_plan::explanation;
use menura_expressions::typing::big_integer;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::internal_model::{
    Dataset, Descriptions, GraphEdge, InternalModel, Relationship, TemporalJoin,
};
use menura_representations::logical_plan::{Operation, PlanNode};
use support::propagation::{
    analyst, home_branch, home_orders, plan_of, region_policy, total_query,
};
use support::{field, located, metrics, model_with, name, orders};

/// The datasets of the chain of `q16_chain_end` on M(10) (R8): 196 in the R1 model, times 10.
const CHAIN_DATASETS: usize = 1_960;

/// The stack of the thread that plans: a quarter of the 2 MiB Rust gives a test thread, so a
/// walk that recursed once per plan level would exhaust it long before the end of the chain.
const PLANNING_STACK_BYTES: usize = 512 * 1024;

/// The name of the dataset at `position` in the chain, from 1.
fn link_name(position: usize) -> String {
    format!("LINK_{position:04}")
}

/// The dataset at `position` in the chain: its key and the key of the next one.
fn link(position: usize) -> Dataset {
    let mut dataset = orders(Vec::new());
    dataset.name = name(&link_name(position));
    dataset.source = format!("main.link_{position:04}");
    dataset.fields = vec![
        field("ID", big_integer(), false),
        field("NEXT_ID", big_integer(), true),
        field("REGION", LogicalType::Text, true),
    ];
    dataset.location = located(&format!("/semantic_model/0/datasets/{position}"));
    dataset
}

/// The relationship from the dataset before `position` (`ORDERS` before the first) to the one
/// at `position`.
fn relationship(position: usize) -> Relationship {
    let (from, from_column) = if position == 1 {
        ("ORDERS".to_owned(), "CUSTOMER_ID")
    } else {
        (link_name(position.saturating_sub(1)), "NEXT_ID")
    };
    Relationship {
        name: name(&format!("TO_{}", link_name(position))),
        from: name(&from),
        to: name(&link_name(position)),
        from_columns: vec![name(from_column)],
        to_columns: vec![name("ID")],
        temporal: None,
        descriptions: Descriptions::default(),
        query_errors: Vec::new(),
        location: located(&format!("/semantic_model/0/relationships/{position}")),
    }
}

/// `ORDERS`, then the chain of [`CHAIN_DATASETS`] datasets, the region policy on the last.
fn deep_chain_model() -> InternalModel {
    let mut datasets = vec![home_orders()];
    datasets.extend((1..=CHAIN_DATASETS).map(link));
    if let Some(last) = datasets.last_mut() {
        last.row_policies = menura_model::internal_model::RowPolicies::new(vec![region_policy()]);
    }
    // The model looks datasets up by name in order.
    datasets.sort_by(|left, right| left.name.cmp(&right.name));
    let base = model_with(datasets, metrics());
    let mut parts = base.parts().clone();
    parts.relationships = (1..=CHAIN_DATASETS).map(relationship).collect();
    parts.graph.edges = parts
        .relationships
        .iter()
        .map(|relationship| GraphEdge {
            relationship: relationship.name.clone(),
            from: relationship.from.clone(),
            to: relationship.to.clone(),
            one_to_one: false,
        })
        .collect();
    InternalModel::new(parts, base.hash().clone())
}

/// `base` with the first relationship of the chain temporal, as the explanation tests make
/// one (VAL-2.17): the walk towards the policy of the last dataset names it.
fn with_temporal_first_link(base: &InternalModel) -> InternalModel {
    let mut parts = base.parts().clone();
    if let Some(first) = parts.relationships.first_mut() {
        first.temporal = Some(TemporalJoin {
            from_time: name("CUSTOMER_ID"),
            population: name("ACTIVE"),
        });
    }
    InternalModel::new(parts, base.hash().clone())
}

/// The number of `SemiJoin` nodes in `plan`, each shared node counted once.
fn semi_joins(plan: &PlanNode) -> usize {
    plan.distinct_nodes()
        .into_iter()
        .filter(|node| matches!(node.operation(), Operation::SemiJoin(_)))
        .count()
}

/// Runs `work` on a thread of [`PLANNING_STACK_BYTES`].
fn on_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(PLANNING_STACK_BYTES)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("the planning thread ran to its end")
}

#[test]
fn r13_e4_6_5c_a_chain_of_1960_datasets_plans_one_semi_join_per_relationship() {
    let model = deep_chain_model();
    let plan = on_small_stack(move || plan_of(&home_branch(), &model, &analyst()));
    assert_eq!(semi_joins(&plan), CHAIN_DATASETS);
}

#[test]
fn r13_e4_6_13_the_explanation_of_a_chain_of_1960_datasets_walks_it_to_its_policy() {
    let model = deep_chain_model();
    let branches = home_branch();
    let plan = on_small_stack({
        let (branches, model) = (branches.clone(), model.clone());
        move || plan_of(&branches, &model, &analyst())
    });
    let explained = with_temporal_first_link(&model);
    let (plan, entries) = on_small_stack(move || {
        let entries =
            explanation(&plan, &branches, &total_query(), &explained).expect("an explanation");
        (plan, entries)
    });
    let propagated: Vec<&ExplanationEntry> = entries
        .iter()
        .filter(|entry| entry.code == "E4-6.10")
        .collect();
    assert_eq!(propagated.len(), 1);
    assert_eq!(
        propagated[0].subject,
        Subject::Policy {
            dataset: name(&link_name(CHAIN_DATASETS)),
            policy: "region_scope".to_owned(),
        }
    );
    assert_eq!(
        propagated[0].reason,
        "a row is visible only if its related rows of LINK_1960 are visible; reaches ORDERS; \
         follows the temporal relationships TO_LINK_0001, through the versions that cover each \
         row's time"
    );
    drop(plan);
}
