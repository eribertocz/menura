//! The explanation of E4 (E4-6.13) reads only what the plan and the model hold: a
//! `Deduplicate` with no home `Scan` under it gets no `E4-4.0e` entry, and a join along a
//! relationship the model does not hold gets no `VAL-2.8` entry.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_contracts::types::common::Grain;
use menura_e4_plan::explanation;
use menura_model::explanation::ExplanationEntry;
use menura_representations::bound_query::BoundQueryParts;
use menura_representations::logical_plan::{Operation, OutputSchema, PlanNode};
use menura_representations::origin::Origin;
use menura_representations::paths::{
    Branch, BranchKind, Branches, ComponentKey, ElementPath, JoinStep, JoinTree, QueryElement,
};
use support::{
    anyone, branches, build_plan, date, dimension, located, metric_reference, model, name, query,
};

fn count_by_region() -> menura_representations::bound_query::BoundQuery {
    query(
        vec![dimension("REGION", None, 0)],
        vec![metric_reference("ORDER_COUNT", 0)],
        BoundQueryParts::default(),
    )
}

fn codes(entries: &[ExplanationEntry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.code).collect()
}

/// A node of `operation` with an empty schema, located at the first dataset.
fn node(operation: Operation) -> PlanNode {
    PlanNode::new(
        operation,
        OutputSchema::new(Vec::new()),
        Origin::Model(located("/semantic_model/0/datasets/0")),
    )
}

/// A `Deduplicate` over `input`, with no group and no identity.
fn deduplicate(input: PlanNode) -> PlanNode {
    node(Operation::Deduplicate {
        input: Box::new(input),
        group: Vec::new(),
        identity: Vec::new(),
    })
}

#[test]
fn e4_6_13_a_deduplicate_without_a_home_scan_has_no_deduplication_entry() {
    let periods = node(Operation::Periods {
        from: date(2026, 1, 1),
        to: date(2026, 1, 31),
        grain: Grain::Month,
        shift: None,
    });
    let scan = node(Operation::Scan {
        dataset: name("ORDERS"),
        row_identity: None,
    });
    let stitch = node(Operation::Stitch {
        branches: vec![deduplicate(scan), deduplicate(periods)],
        keys: Vec::new(),
        columns: Vec::new(),
    });
    let entries = explanation(
        &stitch,
        &branches(&[1]),
        &count_by_region(),
        &model(Vec::new()),
    )
    .expect("an explanation");
    assert_eq!(codes(&entries), ["E4-4.0e"], "{entries:?}");
}

#[test]
fn e4_6_13_a_join_along_a_relationship_the_model_lacks_has_no_temporal_entry() {
    let model = model(Vec::new());
    let query = count_by_region();
    let plan = build_plan(&branches(&[1]), &query, &anyone(), &model).expect("a plan");
    let joined = Branches::new(vec![Branch {
        home: name("ORDERS"),
        kind: BranchKind::Plain,
        components: vec![ComponentKey {
            metric: 0,
            component: 0,
        }],
        join_tree: JoinTree::from_paths(vec![ElementPath {
            element: QueryElement::Dimension(0),
            steps: vec![JoinStep {
                relationship: name("ORDERS_TO_ELSEWHERE"),
                from: name("ORDERS"),
                to: name("ELSEWHERE"),
            }],
        }]),
    }])
    .expect("one branch");
    let entries = explanation(&plan, &joined, &query, &model).expect("an explanation");
    // The join's own entry only: no `VAL-2.8` entry for the relationship the model lacks.
    assert_eq!(codes(&entries), ["E4-4.1"], "{entries:?}");
}
