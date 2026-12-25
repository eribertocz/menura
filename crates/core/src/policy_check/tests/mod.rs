//! The tests of the row-policy check (E5-6.1, E5-6.2), over plans built by hand: `ORDERS`
//! under its `RowPolicy` and a propagation `SemiJoin` to `CUSTOMERS`, joined to `CUSTOMERS`.

mod chains;
mod records;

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
use menura_representations::non_empty::NonEmpty;
use menura_representations::origin::Origin;

use menura_e5_optimize::{NodePath, RewriteOutcome, RewriteRecord, RewriteRule, RewriteSubject};

use super::{CheckedPlans, check_policy_chains};

pub(super) const SUMMARY: &str = "ORDERS_BY_CUSTOMER";

pub(super) fn location() -> SourceLocation {
    SourceLocation {
        pointer: "/semantic_model/0/datasets/0".to_owned(),
        line: 1,
        column: 1,
    }
}

pub(super) fn origin() -> Origin {
    Origin::Model(location())
}

pub(super) fn schema(columns: &[&str]) -> OutputSchema {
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

pub(super) fn node(operation: Operation, columns: &[&str]) -> PlanNode {
    PlanNode::new(operation, schema(columns), origin()).expect("a valid plan node")
}

pub(super) fn scan(dataset: &str, columns: &[&str]) -> PlanNode {
    node(
        Operation::Scan {
            dataset: NormalizedName::new(dataset),
            row_identity: None,
        },
        columns,
    )
}

pub(super) fn column(name: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: None,
        name: Identifier::delimited(name).expect("a name"),
    })
}

pub(super) fn boolean(value: bool) -> Expression {
    Expression::Literal(Literal::Boolean(value))
}

/// `G AND "column" IS NOT NULL`, with the grant `G` given or not.
pub(super) fn predicate(granted: bool, over: &str) -> Expression {
    Expression::Binary {
        operator: BinaryOperator::And,
        left: Box::new(boolean(granted)),
        right: Box::new(Expression::IsNull {
            operand: Box::new(column(over)),
            negated: true,
        }),
    }
}

pub(super) fn row_policy(input: PlanNode, dataset: &str, predicate: Expression) -> PlanNode {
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
    .expect("a valid plan node")
}

pub(super) fn semi_join(input: PlanNode, from: &str) -> PlanNode {
    let columns = input.schema().clone();
    let related = scan("CUSTOMERS", &["CUSTOMER_ID", "SEGMENT"]);
    PlanNode::new(
        Operation::SemiJoin(SemiJoinOperation::new(
            input,
            NormalizedName::new("ORDERS_CUSTOMERS"),
            NonEmpty::one(JoinCondition {
                left: ColumnName::new(from),
                right: ColumnName::new("CUSTOMER_ID"),
            }),
            None,
            related.clone(),
            std::sync::Arc::new(row_policy(related, "CUSTOMERS", predicate(true, "SEGMENT"))),
        )),
        columns,
        origin(),
    )
    .expect("a valid plan node")
}

/// The visible rows of `ORDERS` over `home`, a `Scan` of it or of its summary, whose columns
/// `region` and `customer` hold the base fields `REGION` and `CUSTOMER_ID`.
pub(super) fn visible_orders(
    home: PlanNode,
    region: &str,
    customer: &str,
    granted: bool,
) -> PlanNode {
    semi_join(
        row_policy(home, "ORDERS", predicate(granted, region)),
        customer,
    )
}

pub(super) fn orders_scan() -> PlanNode {
    scan("ORDERS", &["CUSTOMER_ID", "REGION"])
}

/// The branch over `rows`, joined to `CUSTOMERS`, under an `Aggregate`.
pub(super) fn branch(rows: PlanNode) -> PlanNode {
    joined_branch(rows, customers(true))
}

/// The joined rows of `CUSTOMERS` under their `RowPolicy`, whose grant is `granted`.
pub(super) fn customers(granted: bool) -> PlanNode {
    row_policy(
        scan("CUSTOMERS", &["J.CUSTOMER_ID", "J.SEGMENT"]),
        "CUSTOMERS",
        predicate(granted, "J.SEGMENT"),
    )
}

/// The branch over `rows`, joined to the rows `right` of `CUSTOMERS`, under an `Aggregate`.
pub(super) fn joined_branch(rows: PlanNode, right: PlanNode) -> PlanNode {
    let names: Vec<String> = rows
        .schema()
        .columns()
        .iter()
        .chain(right.schema().columns())
        .map(|column| column.name.as_str().to_owned())
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let join = node(
        Operation::Join {
            left: Box::new(rows),
            right: Box::new(right),
            relationship: NormalizedName::new("ORDERS_CUSTOMERS"),
            kind: JoinKind::Left,
            on: NonEmpty::one(JoinCondition {
                left: ColumnName::new("CUSTOMER_ID"),
                right: ColumnName::new("J.CUSTOMER_ID"),
            }),
            temporal: None,
            right_prefix: ColumnPrefix::new("J."),
        },
        &names,
    );
    aggregate(join)
}

/// The `Stitch` of `branches`, with no key and no column.
pub(super) fn stitch(branches: Vec<PlanNode>) -> PlanNode {
    node(
        Operation::Stitch {
            branches,
            keys: Vec::new(),
            columns: Vec::new(),
        },
        &[],
    )
}

pub(super) fn aggregate(input: PlanNode) -> PlanNode {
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
pub(super) fn planned(granted: bool) -> PlanNode {
    branch(visible_orders(
        orders_scan(),
        "REGION",
        "CUSTOMER_ID",
        granted,
    ))
}

/// A model with `ORDERS_BY_CUSTOMER`, a summary of `ORDERS` whose dimensions map `REGION` to
/// `S_REGION` and `CUSTOMER_ID` to `S_CUSTOMER`.
pub(super) fn model() -> InternalModel {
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

pub(super) fn hash() -> Sha256Hash {
    Sha256Hash::try_from("0".repeat(64)).expect("a hash")
}

/// The applied record of `rule` for the node at `steps` of its input plan.
pub(super) fn applied(rule: RewriteRule, steps: &[usize]) -> RewriteRecord {
    RewriteRecord {
        rule,
        subject: RewriteSubject::Node(NodePath::new(steps.to_vec())),
        outcome: RewriteOutcome::Applied,
    }
}

/// Whether `optimized`, with `records`, passes the check against `planned`.
pub(super) fn check(planned: &PlanNode, optimized: &PlanNode, records: &[RewriteRecord]) -> bool {
    let plans = CheckedPlans {
        planned,
        optimized,
        records,
    };
    check_policy_chains(plans, &model()).is_ok()
}

/// Whether `optimized`, with no record, passes the check against the plan E4 builds.
pub(super) fn passes(optimized: &PlanNode) -> bool {
    check(&planned(true), optimized, &[])
}
