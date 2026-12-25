//! Models with relationships and row policies on other datasets than the home dataset, for
//! the propagation tests (E4-6.5 to E4-6.10).

use menura_contracts::types::common::LogicalType;
use menura_expressions::typing::{big_integer, decimal};
use menura_model::expression::Expression;
use menura_model::internal_model::{
    AccessMode, Dataset, DatasetAccess, Descriptions, GraphEdge, InternalModel, Relationship,
    RoleName, RowPolicy,
};
use menura_representations::bound_query::{BoundQuery, BoundQueryParts};
use menura_representations::logical_plan::{Operation, PlanNode};
use menura_representations::paths::{
    Branch, BranchKind, Branches, ComponentKey, JoinStep, JoinTree,
};

use super::plan::{chain, column_names, kind};
use menura_security::AdmittedSecurityContext;

use super::{
    build_plan, field, located, metric_reference, metrics, model_with, name, orders, policy, query,
    user,
};

/// One relationship of a test model: name, `from` dataset and column, `to` dataset and
/// column.
pub(crate) type Link = (
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str),
);

fn dataset(dataset_name: &str, index: usize, fields: &[(&str, LogicalType, bool)]) -> Dataset {
    let mut dataset = orders(Vec::new());
    dataset.name = name(dataset_name);
    dataset.source = format!("main.{}", dataset_name.to_lowercase());
    dataset.fields = fields
        .iter()
        .map(|(field_name, logical_type, nullable)| {
            field(field_name, logical_type.clone(), *nullable)
        })
        .collect();
    dataset.location = located(&format!("/semantic_model/0/datasets/{index}"));
    dataset
}

/// `ORDERS`, the home dataset: an amount and three foreign keys, all nullable.
pub(crate) fn home_orders() -> Dataset {
    dataset(
        "ORDERS",
        0,
        &[
            ("AMOUNT", decimal(12, 2), true),
            ("BILLED_TO", big_integer(), true),
            ("CUSTOMER_ID", big_integer(), true),
            ("REGION", LogicalType::Text, true),
            ("SHIPPED_TO", big_integer(), true),
            ("WAREHOUSE_ID", big_integer(), true),
        ],
    )
}

/// `CUSTOMERS`: a store and an owner key.
pub(crate) fn customers() -> Dataset {
    dataset(
        "CUSTOMERS",
        1,
        &[
            ("CUSTOMER_ID", big_integer(), false),
            ("REGION", LogicalType::Text, true),
            ("STORE_ID", big_integer(), true),
            ("TEAM", LogicalType::Text, true),
        ],
    )
}

/// `STORES`: a region and an owner, who is a customer.
pub(crate) fn stores() -> Dataset {
    dataset(
        "STORES",
        2,
        &[
            ("OWNER_ID", big_integer(), true),
            ("REGION", LogicalType::Text, true),
            ("STORE_ID", big_integer(), false),
        ],
    )
}

/// `WAREHOUSES`: a store.
pub(crate) fn warehouses() -> Dataset {
    dataset(
        "WAREHOUSES",
        3,
        &[
            ("STORE_ID", big_integer(), true),
            ("WAREHOUSE_ID", big_integer(), false),
        ],
    )
}

/// `dataset` with `policies`.
pub(crate) fn with_policies(mut dataset: Dataset, policies: Vec<RowPolicy>) -> Dataset {
    dataset.row_policies = menura_model::internal_model::RowPolicies::new(policies);
    dataset
}

/// `dataset` readable only by `roles`.
pub(crate) fn readable_by(mut dataset: Dataset, roles: &[&str]) -> Dataset {
    dataset.access = Some(DatasetAccess {
        mode: AccessMode::Roles(roles.iter().map(|role| RoleName::new(role)).collect()),
        fields: Vec::new(),
    });
    dataset
}

/// `ORDERS` to `CUSTOMERS`.
pub(crate) const ORDERS_TO_CUSTOMERS: Link = (
    "ORDERS_TO_CUSTOMERS",
    ("ORDERS", "CUSTOMER_ID"),
    ("CUSTOMERS", "CUSTOMER_ID"),
);

/// `CUSTOMERS` to `STORES`.
pub(crate) const CUSTOMERS_TO_STORES: Link = (
    "CUSTOMERS_TO_STORES",
    ("CUSTOMERS", "STORE_ID"),
    ("STORES", "STORE_ID"),
);

/// `STORES` back to `CUSTOMERS`, by owner: closes a cycle with [`CUSTOMERS_TO_STORES`].
pub(crate) const STORE_OWNER: Link = (
    "STORE_OWNER",
    ("STORES", "OWNER_ID"),
    ("CUSTOMERS", "CUSTOMER_ID"),
);

/// `ORDERS` to `CUSTOMERS`, by the billed customer.
pub(crate) const BILLED_TO: Link = (
    "BILLED_TO",
    ("ORDERS", "BILLED_TO"),
    ("CUSTOMERS", "CUSTOMER_ID"),
);

/// `ORDERS` to `CUSTOMERS`, by the shipped-to customer.
pub(crate) const SHIPPED_TO: Link = (
    "SHIPPED_TO",
    ("ORDERS", "SHIPPED_TO"),
    ("CUSTOMERS", "CUSTOMER_ID"),
);

/// `ORDERS` to `WAREHOUSES`.
pub(crate) const ORDERS_TO_WAREHOUSES: Link = (
    "ORDERS_TO_WAREHOUSES",
    ("ORDERS", "WAREHOUSE_ID"),
    ("WAREHOUSES", "WAREHOUSE_ID"),
);

/// `WAREHOUSES` to `STORES`: with [`ORDERS_TO_CUSTOMERS`] and [`CUSTOMERS_TO_STORES`], a
/// diamond from `ORDERS` to `STORES`.
pub(crate) const WAREHOUSES_TO_STORES: Link = (
    "WAREHOUSES_TO_STORES",
    ("WAREHOUSES", "STORE_ID"),
    ("STORES", "STORE_ID"),
);

/// A model with `datasets`, the relationships `links` (all usable, so all in the graph) and
/// the metrics of [`metrics`].
pub(crate) fn linked_model(datasets: Vec<Dataset>, links: &[Link]) -> InternalModel {
    let base = model_with(datasets, metrics());
    let mut parts = base.parts().clone();
    let mut sorted: Vec<&Link> = links.iter().collect();
    sorted.sort_by_key(|link| link.0);
    parts.relationships = sorted
        .iter()
        .enumerate()
        .map(
            |(index, (relationship, (from, from_column), (to, to_column)))| Relationship {
                name: name(relationship),
                from: name(from),
                to: name(to),
                from_columns: vec![name(from_column)],
                to_columns: vec![name(to_column)],
                temporal: None,
                descriptions: Descriptions::default(),
                query_errors: Vec::new(),
                location: located(&format!("/semantic_model/0/relationships/{index}")),
            },
        )
        .collect();
    parts.graph.edges = sorted
        .iter()
        .map(|(relationship, (from, _), (to, _))| GraphEdge {
            relationship: name(relationship),
            from: name(from),
            to: name(to),
            one_to_one: false,
        })
        .collect();
    InternalModel::new(parts, base.hash().clone())
}

/// The step across `link`.
pub(crate) fn across(link: Link) -> JoinStep {
    let (relationship, (from, _), (to, _)) = link;
    JoinStep {
        relationship: name(relationship),
        from: name(from),
        to: name(to),
    }
}

/// The single branch on `ORDERS` with one component of the first metric and no join.
pub(crate) fn home_branch() -> Branches {
    Branches::new(vec![Branch {
        home: name("ORDERS"),
        kind: BranchKind::Plain,
        components: vec![ComponentKey {
            metric: 0,
            component: 0,
        }],
        join_tree: JoinTree::default(),
    }])
    .expect("one branch")
}

/// A one-line outline of the visible rows under `node`: each `Scan` with its dataset and
/// columns, each `RowPolicy`, and each `SemiJoin` with its relationship, keys, `related_all`,
/// `related_visible` and input.
pub(crate) fn outline(node: &PlanNode) -> String {
    match node.operation() {
        Operation::Scan { dataset, .. } => format!(
            "Scan {} [{}]",
            dataset.as_str(),
            column_names(node).join(", ")
        ),
        Operation::RowPolicy(row_policy) => format!("RowPolicy({})", outline(row_policy.input())),
        Operation::SemiJoin(semi_join) => {
            let keys: Vec<String> = semi_join
                .on()
                .iter()
                .map(|condition| {
                    format!("{}={}", condition.left.as_str(), condition.right.as_str())
                })
                .collect();
            format!(
                "SemiJoin {} on {} all({}) visible({}) over({})",
                semi_join.relationship().as_str(),
                keys.join(", "),
                outline(semi_join.related_all()),
                outline(semi_join.related_visible()),
                outline(semi_join.input())
            )
        }
        _ => format!("{}({})", kind(node), outline_first_input(node)),
    }
}

fn outline_first_input(node: &PlanNode) -> String {
    node.inputs()
        .first()
        .map_or_else(String::new, |input| outline(input))
}

/// The predicates of every `RowPolicy` under `node`, inputs before `related_all` before
/// `related_visible`, depth first.
pub(crate) fn filter_predicates(node: &PlanNode) -> Vec<Expression> {
    let mut found = Vec::new();
    if let Operation::RowPolicy(row_policy) = node.operation() {
        found.push(row_policy.predicate().clone());
    }
    for input in node.inputs() {
        found.extend(filter_predicates(input));
    }
    found
}

/// The relationships of the `SemiJoin` nodes over the `Scan` of `plan`, from the `Scan` up.
pub(crate) fn semi_join_relationships(plan: &PlanNode) -> Vec<String> {
    let mut found: Vec<String> = chain(plan)
        .into_iter()
        .filter_map(|node| match node.operation() {
            Operation::SemiJoin(semi_join) => Some(semi_join.relationship().as_str().to_owned()),
            _ => None,
        })
        .collect();
    found.reverse();
    found
}

/// The policy of `STORES` and `CUSTOMERS`: the user's regions, for analysts, auditors exempt.
pub(crate) fn region_policy() -> RowPolicy {
    policy(
        "region_scope",
        "region IN (USER_ATTRIBUTE('regions'))",
        Some(&["analyst"]),
        Some(&["auditor"]),
    )
}

/// An analyst of the north region.
pub(crate) fn analyst() -> AdmittedSecurityContext {
    user(r#"["analyst"]"#, r#"{"regions": ["north"]}"#)
}

/// `TOTAL_AMOUNT` with no dimension.
pub(crate) fn total_query() -> BoundQuery {
    query(
        Vec::new(),
        vec![metric_reference("TOTAL_AMOUNT", 0)],
        BoundQueryParts::default(),
    )
}

/// The plan of [`total_query`] over `branches` of `model`, for `context`.
pub(crate) fn plan_of(
    branches: &Branches,
    model: &InternalModel,
    context: &AdmittedSecurityContext,
) -> PlanNode {
    build_plan(branches, &total_query(), context, model).expect("a plan")
}
