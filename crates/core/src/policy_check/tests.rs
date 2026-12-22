//! The tests of the row-policy check (E5-6.1, E5-6.2), over plans built by hand: `ORDERS`
//! under its `RowPolicy` and a propagation `SemiJoin` to `CUSTOMERS`, joined to `CUSTOMERS`.

use menura_contracts::Sha256Hash;
use menura_contracts::types::common::LogicalType;
use menura_model::expression::{BinaryOperator, Expression, Identifier, Literal, Reference};
use menura_model::internal_model::{
    Descriptions, InternalModel, ModelParts, NormalizedName, RelationshipGraph, SourceLocation,
    Summary, SummaryDimension,
};
use menura_representations::logical_plan::{
    JoinCondition, JoinKind, Operation, OutputSchema, PlanNode, PolicyNames, RowPolicyOperation,
    SchemaColumn, SemiJoinOperation,
};
use menura_representations::names::{ColumnName, ColumnPrefix};
use menura_representations::origin::Origin;

use super::{check_policy_chains, checked_generation};
use crate::stop::Stop;

const SUMMARY: &str = "ORDERS_BY_CUSTOMER";

fn location() -> SourceLocation {
    SourceLocation {
        pointer: "/semantic_model/0/datasets/0".to_owned(),
        line: 1,
        column: 1,
    }
}

fn origin() -> Origin {
    Origin::Model(location())
}

fn schema(columns: &[&str]) -> OutputSchema {
    OutputSchema::new(
        columns
            .iter()
            .map(|name| SchemaColumn {
                name: ColumnName::new(name),
                logical_type: LogicalType::Text,
                nullable: true,
            })
            .collect(),
    )
}

fn node(operation: Operation, columns: &[&str]) -> PlanNode {
    PlanNode::new(operation, schema(columns), origin())
}

fn scan(dataset: &str, columns: &[&str]) -> PlanNode {
    node(
        Operation::Scan {
            dataset: NormalizedName::new(dataset),
            row_identity: None,
        },
        columns,
    )
}

fn column(name: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: None,
        name: Identifier::delimited(name).expect("a name"),
    })
}

fn boolean(value: bool) -> Expression {
    Expression::Literal(Literal::Boolean(value))
}

/// `G AND "column" IS NOT NULL`, with the grant `G` given or not.
fn predicate(granted: bool, over: &str) -> Expression {
    Expression::Binary {
        operator: BinaryOperator::And,
        left: Box::new(boolean(granted)),
        right: Box::new(Expression::IsNull {
            operand: Box::new(column(over)),
            negated: true,
        }),
    }
}

fn row_policy(input: PlanNode, dataset: &str, predicate: Expression) -> PlanNode {
    let columns = input.schema().clone();
    PlanNode::new(
        Operation::RowPolicy(RowPolicyOperation::new(
            input,
            NormalizedName::new(dataset),
            PolicyNames {
                applicable: vec!["scope".to_owned()],
                explained: vec!["scope".to_owned()],
            },
            predicate,
        )),
        columns,
        origin(),
    )
}

fn semi_join(input: PlanNode, from: &str) -> PlanNode {
    let columns = input.schema().clone();
    let related = scan("CUSTOMERS", &["CUSTOMER_ID", "SEGMENT"]);
    PlanNode::new(
        Operation::SemiJoin(SemiJoinOperation::new(
            input,
            NormalizedName::new("ORDERS_CUSTOMERS"),
            vec![JoinCondition {
                left: ColumnName::new(from),
                right: ColumnName::new("CUSTOMER_ID"),
            }],
            None,
            related.clone(),
            row_policy(related, "CUSTOMERS", predicate(true, "SEGMENT")),
        )),
        columns,
        origin(),
    )
}

/// The visible rows of `ORDERS` over `home`, a `Scan` of it or of its summary, whose columns
/// `region` and `customer` hold the base fields `REGION` and `CUSTOMER_ID`.
fn visible_orders(home: PlanNode, region: &str, customer: &str, granted: bool) -> PlanNode {
    semi_join(
        row_policy(home, "ORDERS", predicate(granted, region)),
        customer,
    )
}

fn orders_scan() -> PlanNode {
    scan("ORDERS", &["CUSTOMER_ID", "REGION"])
}

/// The branch over `rows`, joined to `CUSTOMERS`, under an `Aggregate`.
fn branch(rows: PlanNode) -> PlanNode {
    let right = row_policy(
        scan("CUSTOMERS", &["J.CUSTOMER_ID", "J.SEGMENT"]),
        "CUSTOMERS",
        predicate(true, "J.SEGMENT"),
    );
    let join = node(
        Operation::Join {
            left: Box::new(rows),
            right: Box::new(right),
            relationship: NormalizedName::new("ORDERS_CUSTOMERS"),
            kind: JoinKind::Left,
            on: vec![JoinCondition {
                left: ColumnName::new("CUSTOMER_ID"),
                right: ColumnName::new("J.CUSTOMER_ID"),
            }],
            temporal: None,
            right_prefix: ColumnPrefix::new("J."),
        },
        &["CUSTOMER_ID", "REGION", "J.CUSTOMER_ID", "J.SEGMENT"],
    );
    aggregate(join)
}

fn aggregate(input: PlanNode) -> PlanNode {
    node(
        Operation::Aggregate {
            input: Box::new(input),
            keys: Vec::new(),
            components: Vec::new(),
        },
        &[],
    )
}

/// The plan E4 builds.
fn planned(granted: bool) -> PlanNode {
    branch(visible_orders(
        orders_scan(),
        "REGION",
        "CUSTOMER_ID",
        granted,
    ))
}

/// A model with `ORDERS_BY_CUSTOMER`, a summary of `ORDERS` whose dimensions map `REGION` to
/// `S_REGION` and `CUSTOMER_ID` to `S_CUSTOMER`.
fn model() -> InternalModel {
    let dimension = |field: &str, base: &str| SummaryDimension {
        field: NormalizedName::new(field),
        base: NormalizedName::new(base),
        grain: None,
    };
    let parts = ModelParts {
        name: NormalizedName::new("SHOP"),
        descriptions: Descriptions::default(),
        datasets: Vec::new(),
        relationships: Vec::new(),
        graph: RelationshipGraph::default(),
        metrics: Vec::new(),
        security_context: None,
        summaries: vec![Summary {
            dataset: NormalizedName::new(SUMMARY),
            of: NormalizedName::new("ORDERS"),
            dimensions: vec![
                dimension("S_CUSTOMER", "CUSTOMER_ID"),
                dimension("S_REGION", "REGION"),
            ],
            measures: Vec::new(),
            coverage_field: NormalizedName::new("S_REGION"),
            definition_hash: hash(),
            location: location(),
        }],
        checks: Vec::new(),
        unusable: Vec::new(),
        warnings: Vec::new(),
    };
    InternalModel::new(parts, hash())
}

fn hash() -> Sha256Hash {
    Sha256Hash::try_from("0".repeat(64)).expect("a hash")
}

fn passes(optimized: &PlanNode) -> bool {
    check_policy_chains(&planned(true), optimized, &model()).is_ok()
}

#[test]
fn e5_6_1_unchanged_chain_passes() {
    assert!(passes(&planned(true)));
    let without_join = aggregate(visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", true));
    assert!(passes(&without_join), "E5-3.1 drops a Join with its chain");
    let wider_scan = scan("ORDERS", &["AMOUNT", "CUSTOMER_ID", "REGION"]);
    let merged = branch(visible_orders(wider_scan, "REGION", "CUSTOMER_ID", true));
    assert!(
        passes(&merged),
        "E5-3.4 widens the home Scan under the same chain"
    );
    let summary = scan(SUMMARY, &["S_CUSTOMER", "S_REGION"]);
    let summary_branch = branch(visible_orders(summary, "S_REGION", "S_CUSTOMER", true));
    assert!(
        passes(&summary_branch),
        "E5-3.5 maps the chain onto the summary"
    );
}

#[test]
fn e5_6_1_folded_branch_keeps_its_row_policy_alone() {
    let folded = branch(row_policy(
        orders_scan(),
        "ORDERS",
        predicate(false, "REGION"),
    ));
    assert!(check_policy_chains(&planned(false), &folded, &model()).is_ok());
    let granted = branch(row_policy(
        orders_scan(),
        "ORDERS",
        predicate(true, "REGION"),
    ));
    assert!(
        check_policy_chains(&planned(true), &granted, &model()).is_err(),
        "only a FALSE grant folds"
    );
}

#[test]
fn e5_6_1_removed_policy_fails() {
    let without_policy = branch(semi_join(orders_scan(), "CUSTOMER_ID"));
    assert!(!passes(&without_policy));
    let without_any = branch(orders_scan());
    assert!(!passes(&without_any));
}

#[test]
fn e5_6_1_semijoin_removed_fails() {
    let without_semi_join = branch(row_policy(
        orders_scan(),
        "ORDERS",
        predicate(true, "REGION"),
    ));
    assert!(!passes(&without_semi_join));
}

#[test]
fn e5_6_1_reordered_chain_fails() {
    let reordered = branch(row_policy(
        semi_join(orders_scan(), "CUSTOMER_ID"),
        "ORDERS",
        predicate(true, "REGION"),
    ));
    assert!(!passes(&reordered));
}

#[test]
fn e5_6_1_orphan_policy_node_fails() {
    let rows = visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", true);
    let Operation::Aggregate { input, .. } = planned(true).operation().clone() else {
        panic!("an Aggregate");
    };
    let over_join = aggregate(row_policy(*input, "ORDERS", predicate(true, "REGION")));
    assert!(!passes(&over_join), "a RowPolicy above a Join");
    let over_aggregate = row_policy(aggregate(rows), "ORDERS", predicate(true, "REGION"));
    assert!(!passes(&over_aggregate), "a RowPolicy above an Aggregate");
}

#[test]
fn e5_6_1_summary_chain_unmapped_fails() {
    let summary = || scan(SUMMARY, &["S_CUSTOMER", "S_REGION"]);
    let unmapped_policy = branch(visible_orders(summary(), "REGION", "S_CUSTOMER", true));
    assert!(
        !passes(&unmapped_policy),
        "the RowPolicy reads a base field"
    );
    let unmapped_key = branch(visible_orders(summary(), "S_REGION", "CUSTOMER_ID", true));
    assert!(!passes(&unmapped_key), "the SemiJoin keys a base field");
    let lost_semi_join = branch(row_policy(summary(), "ORDERS", predicate(true, "S_REGION")));
    assert!(!passes(&lost_semi_join), "the SemiJoin is dropped");
}

#[test]
fn e5_6_2_internal_before_e6() {
    let without_policy = branch(semi_join(orders_scan(), "CUSTOMER_ID"));
    let mut generated = false;
    let result = checked_generation(&planned(true), &without_policy, &model(), || {
        generated = true;
        Ok(())
    });
    assert!(!generated, "no E6 check runs after the check fails");
    let Err(stop @ Stop::Internal(_)) = result else {
        panic!("an internal error");
    };
    let diagnostic = stop.into_diagnostic();
    assert_eq!(diagnostic.code, "E_INTERNAL");
    assert_eq!(diagnostic.location, None);
    assert!(diagnostic.message.contains("stage E5"));
}
