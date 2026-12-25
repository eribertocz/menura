//! The plans the unused-join tests are built from: a home `Scan` of `ORDERS` joined to
//! `CUSTOMERS` and `REGIONS`, under a metric branch.

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{AggregateCall, Expression, Identifier, Reference, SimpleAggregate};
use menura_model::internal_model::{NormalizedName, SourceLocation};
use menura_representations::logical_plan::{
    AggregateComponent, JoinCondition, JoinKind, NamedExpression, Operation, OutputSchema,
    PlanNode, SchemaColumn,
};
use menura_representations::names::{ColumnName, ColumnPrefix};
use menura_representations::non_empty::NonEmpty;
use menura_representations::origin::Origin;

use crate::context::RewriteContext;
use crate::evidence::Evidence;
use crate::record::{NodePath, RewriteOutcome, RewriteRecord, RewriteRule, RewriteSubject};
use crate::rewrites::unused_joins::rewrite;
use crate::test_support::{empty_query, shop_model, shop_schema};

/// The column of the synthesized home row identity.
pub(super) const ROW_IDENTITY: &str = "ROW_IDENTITY";
/// The prefix of the columns of the `CUSTOMERS` join instance.
pub(super) const CUSTOMERS: &str = "ORDERS_TO_CUSTOMERS.";
/// The prefix of the columns of the `REGIONS` join instance, reached through `CUSTOMERS`.
pub(super) const REGIONS: &str = "ORDERS_TO_CUSTOMERS.CUSTOMERS_TO_REGIONS.";

/// The origin of every test node.
pub(super) fn origin() -> Origin {
    Origin::Model(SourceLocation {
        pointer: "/semantic_model/0".to_owned(),
        line: 1,
        column: 1,
    })
}

/// A nullable integer column `name`.
pub(super) fn column(name: &str) -> SchemaColumn {
    SchemaColumn {
        name: ColumnName::new(name),
        logical_type: serde_json::from_str::<LogicalType>(
            r#"{"kind": "integer", "bits": 32, "signed": true}"#,
        )
        .expect("a logical type"),
        nullable: true,
    }
}

/// The schema of the columns `names`, in order.
pub(super) fn schema(names: &[String]) -> OutputSchema {
    OutputSchema::new(names.iter().map(|name| column(name)).collect())
}

/// The names of the columns of `node`, in order.
pub(super) fn names(node: &PlanNode) -> Vec<String> {
    node.schema()
        .columns()
        .iter()
        .map(|column| column.name.as_str().to_owned())
        .collect()
}

/// The reference to the plan column `name`.
pub(super) fn reference(name: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: None,
        name: Identifier::delimited(name).expect("a non-empty name"),
    })
}

/// The home `Scan` of `ORDERS`, with the row identity when `with_identity`.
pub(super) fn home_scan(with_identity: bool) -> PlanNode {
    let mut columns = vec!["CUSTOMER_ID".to_owned(), "AMOUNT".to_owned()];
    if with_identity {
        columns.push(ROW_IDENTITY.to_owned());
    }
    PlanNode::new(
        Operation::Scan {
            dataset: NormalizedName::new("ORDERS"),
            row_identity: with_identity.then(|| ColumnName::new(ROW_IDENTITY)),
        },
        schema(&columns),
        origin(),
    )
    .expect("a valid plan node")
}

/// The joined `Scan` of `dataset`, whose columns are `fields` under `prefix`.
pub(super) fn joined_scan(dataset: &str, prefix: &str, fields: &[&str]) -> PlanNode {
    let columns: Vec<String> = fields
        .iter()
        .map(|field| format!("{prefix}{field}"))
        .collect();
    PlanNode::new(
        Operation::Scan {
            dataset: NormalizedName::new(dataset),
            row_identity: None,
        },
        schema(&columns),
        origin(),
    )
    .expect("a valid plan node")
}

/// `Join(left, right)` along `relationship`, on `left_column = right_column`.
pub(super) fn join(
    left: PlanNode,
    right: PlanNode,
    relationship: &str,
    left_column: &str,
    right_column: &str,
    prefix: &str,
) -> PlanNode {
    let mut columns = names(&left);
    columns.extend(names(&right));
    PlanNode::new(
        Operation::Join {
            left: Box::new(left),
            right: Box::new(right),
            relationship: NormalizedName::new(relationship),
            kind: JoinKind::Left,
            on: NonEmpty::one(JoinCondition {
                left: ColumnName::new(left_column),
                right: ColumnName::new(right_column),
            }),
            temporal: None,
            right_prefix: ColumnPrefix::new(prefix),
        },
        schema(&columns),
        origin(),
    )
    .expect("a valid plan node")
}

/// `home` joined to `CUSTOMERS`.
pub(super) fn join_customers(home: PlanNode) -> PlanNode {
    join(
        home,
        joined_scan(
            "CUSTOMERS",
            CUSTOMERS,
            &["CUSTOMER_ID", "REGION_ID", "SEGMENT"],
        ),
        "ORDERS_TO_CUSTOMERS",
        "CUSTOMER_ID",
        &format!("{CUSTOMERS}CUSTOMER_ID"),
        CUSTOMERS,
    )
}

/// `customers`, a plan that joins `CUSTOMERS`, joined to `REGIONS` from `CUSTOMERS`.
pub(super) fn join_regions(customers: PlanNode) -> PlanNode {
    join(
        customers,
        joined_scan("REGIONS", REGIONS, &["REGION_ID", "NAME"]),
        "CUSTOMERS_TO_REGIONS",
        &format!("{CUSTOMERS}REGION_ID"),
        &format!("{REGIONS}REGION_ID"),
        REGIONS,
    )
}

/// `Filter(input, predicate)`.
pub(super) fn filter(input: PlanNode, predicate: Expression) -> PlanNode {
    let columns = names(&input);
    PlanNode::new(
        Operation::Filter {
            input: Box::new(input),
            predicate,
        },
        schema(&columns),
        origin(),
    )
    .expect("a valid plan node")
}

/// `Deduplicate(input, group, identity)` with the row identity.
pub(super) fn deduplicate(input: PlanNode, group: Vec<Expression>) -> PlanNode {
    let columns = names(&input);
    PlanNode::new(
        Operation::Deduplicate {
            input: Box::new(input),
            group,
            identity: NonEmpty::one(ColumnName::new(ROW_IDENTITY)),
        },
        schema(&columns),
        origin(),
    )
    .expect("a valid plan node")
}

/// `Aggregate(input, keys, components)`: the keys are the `key` columns, named `KEY_n`.
pub(super) fn aggregate(
    input: PlanNode,
    keys: &[&str],
    components: Vec<AggregateComponent>,
) -> PlanNode {
    let keys: Vec<NamedExpression> = keys
        .iter()
        .enumerate()
        .map(|(position, key)| NamedExpression {
            name: ColumnName::new(&format!("KEY_{position}")),
            expression: reference(key),
            derived: None,
        })
        .collect();
    let mut columns: Vec<String> = keys
        .iter()
        .map(|key| key.name.as_str().to_owned())
        .collect();
    columns.extend(
        components
            .iter()
            .map(|component| component.name.as_str().to_owned()),
    );
    PlanNode::new(
        Operation::Aggregate {
            input: Box::new(input),
            keys,
            components,
        },
        schema(&columns),
        origin(),
    )
    .expect("a valid plan node")
}

/// `SUM(argument)` named `TOTAL`.
pub(super) fn sum(argument: &str) -> AggregateComponent {
    AggregateComponent {
        name: ColumnName::new("TOTAL"),
        call: AggregateCall::Simple {
            function: SimpleAggregate::Sum,
            argument: Box::new(reference(argument)),
        },
        filter: None,
        recomposition: None,
    }
}

/// The metric branch `Aggregate(Deduplicate(body), keys, SUM(AMOUNT))`.
pub(super) fn metric_branch(body: PlanNode, keys: &[&str]) -> PlanNode {
    let group = keys.iter().map(|key| reference(key)).collect();
    aggregate(deduplicate(body, group), keys, vec![sum("AMOUNT")])
}

/// The metric branch over `home` without joins: what an applied rewrite leaves.
pub(super) fn branch_without_joins(home: PlanNode, keys: &[&str]) -> PlanNode {
    aggregate(home, keys, vec![sum("AMOUNT")])
}

/// Runs the rewrite on `plan` with no catalog state, returning the plan and its records.
pub(super) fn run(plan: PlanNode) -> (PlanNode, Vec<RewriteRecord>) {
    let model = shop_model();
    let schema = shop_schema();
    let query = empty_query();
    let context = RewriteContext {
        query: &query,
        model: &model,
        schema: &schema,
        evidence: Evidence::new(&model, None),
    };
    let mut records = Vec::new();
    let plan = rewrite(&plan, &context, &mut records).unwrap_or(plan);
    (plan, records)
}

/// The record of E5-3.1 for the node at `steps`, applied.
pub(super) fn applied(steps: &[usize]) -> RewriteRecord {
    RewriteRecord {
        rule: RewriteRule::RemoveUnusedJoins,
        subject: RewriteSubject::Node(NodePath::new(steps.to_vec())),
        outcome: RewriteOutcome::Applied,
    }
}

/// Asserts that the rewrite keeps `plan`, its one `Join` being at `steps`, and records
/// nothing: a used join is not considered (E5-3.8).
pub(super) fn assert_kept(plan: &PlanNode, steps: &[usize]) {
    let (rewritten, records) = run(plan.clone());

    assert_eq!(&rewritten, plan);
    assert!(records.is_empty(), "the join at {steps:?} is recorded");
}
