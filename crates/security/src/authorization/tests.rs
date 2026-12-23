//! E2-4.1, E2-4.2, E2-4.3, E2-4.6 and E2-4.8, as the `security` crate decides them.

use menura_contracts::Sha256Hash;
use menura_contracts::types::audit_record::Access;
use menura_model::expression::{Expression, Identifier, Reference};
use menura_model::internal_model::{
    AccessMode, ContextMetric, ContextModifier, FieldPath, InternalModel, Metric,
    RemovedDimensions, RoleName, WindowFrame, WindowMetric,
};
use menura_representations::bound_query::{AuthorizationRule, AuthorizedObject, MetricPath};

use super::test_model::{metric, model, model_with, name, user};
use super::{Authorization, AuthorizationIndex};

fn field(dataset: &str, field: &str) -> FieldPath {
    FieldPath {
        dataset: name(dataset),
        field: name(field),
    }
}

fn semantic(metric: &str) -> MetricPath {
    MetricPath::SemanticModel(name(metric))
}

#[test]
fn e2_4_1_a_dataset_is_granted_by_its_access_rule() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let authorization = Authorization::new(&model, &index, &analyst);
    let orders = authorization.dataset(&name("ORDERS"));
    assert_eq!(orders.object, AuthorizedObject::Dataset(name("ORDERS")));
    assert_eq!(orders.access, Access::Granted);
    assert_eq!(
        orders.rule,
        AuthorizationRule::DatasetAccess(AccessMode::Roles(vec![
            RoleName::new("admin"),
            RoleName::new("analyst"),
        ]))
    );
    assert_eq!(
        authorization.dataset(&name("CUSTOMERS")).access,
        Access::Granted
    );
    assert_eq!(
        authorization.dataset(&name("SECRETS")).access,
        Access::Denied
    );
}

#[test]
fn e2_4_1_a_dataset_without_access_is_denied() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let admin = user(&["admin"]);
    let closed = Authorization::new(&model, &index, &admin).dataset(&name("CLOSED"));
    assert_eq!(closed.access, Access::Denied);
    assert_eq!(closed.rule, AuthorizationRule::NoDatasetAccess);
}

#[test]
fn e2_4_1_undeclared_roles_grant_nothing() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let stranger = user(&["ADMIN", "auditor"]);
    let authorization = Authorization::new(&model, &index, &stranger);
    assert_eq!(
        authorization.dataset(&name("SECRETS")).access,
        Access::Denied
    );
    assert_eq!(
        authorization.dataset(&name("ORDERS")).access,
        Access::Denied
    );
    assert_eq!(
        authorization.dataset(&name("CUSTOMERS")).access,
        Access::Granted
    );
}

#[test]
fn e2_4_6_an_internal_dataset_is_denied_to_every_user() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let admin = user(&["admin", "analyst"]);
    let summary = Authorization::new(&model, &index, &admin).dataset(&name("SUMMARY"));
    assert_eq!(summary.access, Access::Denied);
    assert_eq!(
        summary.rule,
        AuthorizationRule::DatasetAccess(AccessMode::Internal)
    );
}

#[test]
fn e2_4_2_a_restricted_field_needs_one_of_its_roles() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let admin = user(&["admin"]);
    let unit_cost = field("ORDERS", "UNIT_COST");
    let denied = Authorization::new(&model, &index, &analyst).field(&unit_cost);
    assert_eq!(denied.access, Access::Denied);
    assert_eq!(
        denied.rule,
        AuthorizationRule::FieldRestriction(vec![RoleName::new("admin")])
    );
    assert_eq!(
        Authorization::new(&model, &index, &admin)
            .field(&unit_cost)
            .access,
        Access::Granted
    );
}

#[test]
fn e2_4_2_a_field_reading_a_protected_column_is_restricted_too() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let authorization = Authorization::new(&model, &index, &analyst);
    assert_eq!(
        authorization.field(&field("ORDERS", "COST_COPY")).access,
        Access::Denied
    );
    let amount = authorization.field(&field("ORDERS", "AMOUNT"));
    assert_eq!(amount.access, Access::Granted);
    assert_eq!(amount.rule, AuthorizationRule::NoFieldRestriction);
}

#[test]
fn e2_4_3_a_metric_reading_a_restricted_field_is_denied_without_its_role() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let authorization = Authorization::new(&model, &index, &analyst);
    let cost = authorization.metric(&semantic("COST"));
    assert_eq!(cost.object, AuthorizedObject::Metric(semantic("COST")));
    assert_eq!(cost.access, Access::Denied);
    assert_eq!(cost.rule, AuthorizationRule::MetricComponents);
    let total_cost = MetricPath::Dataset {
        dataset: name("ORDERS"),
        metric: name("TOTAL_COST"),
    };
    assert_eq!(authorization.metric(&total_cost).access, Access::Denied);
    assert_eq!(
        authorization.metric(&semantic("REVENUE")).access,
        Access::Granted
    );
}

#[test]
fn e2_4_3_a_metric_reading_an_unauthorized_dataset_is_denied() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let admin = user(&["admin"]);
    let secret = semantic("SECRET_TOTAL");
    assert_eq!(
        Authorization::new(&model, &index, &analyst)
            .metric(&secret)
            .access,
        Access::Denied
    );
    assert_eq!(
        Authorization::new(&model, &index, &admin)
            .metric(&secret)
            .access,
        Access::Granted
    );
}

#[test]
fn e2_4_3_a_derived_metric_needs_every_input() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let admin = user(&["admin"]);
    let margin = semantic("MARGIN");
    assert_eq!(
        Authorization::new(&model, &index, &analyst)
            .metric(&margin)
            .access,
        Access::Denied
    );
    assert_eq!(
        Authorization::new(&model, &index, &admin)
            .metric(&margin)
            .access,
        Access::Granted
    );
}

#[test]
fn e2_4_8_the_subgraph_holds_admitted_datasets_and_readable_relationships_between_them() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let subgraph = Authorization::new(&model, &index, &analyst).subgraph();
    assert_eq!(subgraph.datasets(), &[name("CUSTOMERS"), name("ORDERS")]);
    // `ORDERS_BY_COST` is keyed by the source column `COST`, restricted to admin (E2-4.2).
    assert_eq!(subgraph.relationships(), &[name("ORDERS_TO_CUSTOMERS")]);
    let admin = user(&["admin"]);
    let subgraph = Authorization::new(&model, &index, &admin).subgraph();
    assert_eq!(
        subgraph.relationships(),
        &[
            name("ORDERS_BY_COST"),
            name("ORDERS_TO_CUSTOMERS"),
            name("ORDERS_TO_SECRETS"),
        ]
    );
}

#[test]
fn e2_4_3_a_source_column_read_is_protected_by_the_restrictions_of_that_column() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let admin = user(&["admin"]);
    let scoped = |metric: &str| MetricPath::Dataset {
        dataset: name("ORDERS"),
        metric: name(metric),
    };
    let raw_cost = scoped("RAW_COST");
    assert_eq!(
        Authorization::new(&model, &index, &analyst)
            .metric(&raw_cost)
            .access,
        Access::Denied
    );
    assert_eq!(
        Authorization::new(&model, &index, &admin)
            .metric(&raw_cost)
            .access,
        Access::Granted
    );
    assert_eq!(
        Authorization::new(&model, &index, &analyst)
            .metric(&scoped("RAW_AMOUNT"))
            .access,
        Access::Granted
    );
}

#[test]
fn e2_4_2_a_key_column_that_is_not_a_field_is_protected_by_the_restrictions_of_its_column() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let admin = user(&["admin"]);
    assert!(
        !Authorization::new(&model, &index, &analyst).key_column(&name("ORDERS"), &name("COST"))
    );
    assert!(Authorization::new(&model, &index, &admin).key_column(&name("ORDERS"), &name("COST")));
}

#[test]
fn e2_4_1_a_metric_uses_every_dataset_it_and_its_inputs_read() {
    let model = model();
    let index = AuthorizationIndex::new(&model);
    let analyst = user(&["analyst"]);
    let authorization = Authorization::new(&model, &index, &analyst);
    assert_eq!(
        authorization.metric_datasets(&semantic("MARGIN")),
        vec![name("ORDERS")]
    );
    assert_eq!(
        authorization.metric_datasets(&semantic("SECRET_TOTAL")),
        vec![name("SECRETS")]
    );
}

/// A cumulative window metric `name` over the model metric `base`, along `time_dimension`.
fn window_metric(metric_name: &str, base: &str, time_dimension: FieldPath) -> Metric {
    let mut window = metric(
        metric_name,
        Expression::MetricAggregate(Reference {
            qualifier: None,
            name: Identifier::regular(base).expect("an identifier"),
        }),
    );
    window.window = Some(WindowMetric {
        base: name(base),
        time_dimension,
        frame: WindowFrame::Cumulative,
    });
    window
}

#[test]
fn scy_5_1_8_a_window_metric_is_restricted_by_its_base_and_its_time_dimension() {
    let model = model_with(vec![
        window_metric("COST_RUNNING", "COST", field("ORDERS", "AMOUNT")),
        window_metric("REVENUE_BY_COST", "REVENUE", field("ORDERS", "UNIT_COST")),
        window_metric("REVENUE_RUNNING", "REVENUE", field("ORDERS", "AMOUNT")),
    ]);
    let index = AuthorizationIndex::new(&model);
    let analyst = Authorization::new(&model, &index, &user(&["analyst"]));
    let admin = Authorization::new(&model, &index, &user(&["admin"]));
    for denied in ["COST_RUNNING", "REVENUE_BY_COST"] {
        assert_eq!(
            analyst.metric(&semantic(denied)).access,
            Access::Denied,
            "{denied}"
        );
        assert_eq!(
            admin.metric(&semantic(denied)).access,
            Access::Granted,
            "{denied}"
        );
    }
    assert_eq!(
        analyst.metric(&semantic("REVENUE_RUNNING")).access,
        Access::Granted
    );
}

/// A `share_of_total` metric `name` of the dataset `ORDERS` over the metric `base`.
fn orders_share(metric_name: &str, base: &str) -> Metric {
    let mut share = metric(
        metric_name,
        Expression::MetricAggregate(Reference {
            qualifier: None,
            name: Identifier::regular(base).expect("an identifier"),
        }),
    );
    share.context = Some(ContextMetric {
        base: name(base),
        modifier: ContextModifier::ShareOfTotal(RemovedDimensions::All),
    });
    share
}

#[test]
fn scy_5_1_8_a_dataset_context_metric_reads_the_metric_of_its_own_dataset_first() {
    let mut parts = model().parts().clone();
    let orders = parts
        .datasets
        .iter_mut()
        .find(|dataset| dataset.name == name("ORDERS"))
        .expect("the fixture dataset");
    orders
        .metrics
        .push(orders_share("RAW_COST_SHARE", "RAW_COST"));
    orders
        .metrics
        .push(orders_share("REVENUE_SHARE", "REVENUE"));
    orders.metrics.push(orders_share("COST_SHARE", "COST"));
    orders
        .metrics
        .sort_by(|left, right| left.name.cmp(&right.name));
    let model = InternalModel::new(parts, Sha256Hash::try_from("0".repeat(64)).expect("a hash"));
    let index = AuthorizationIndex::new(&model);
    let analyst = Authorization::new(&model, &index, &user(&["analyst"]));
    let of_orders = |metric: &str| MetricPath::Dataset {
        dataset: name("ORDERS"),
        metric: name(metric),
    };
    // RAW_COST is the dataset metric of ORDERS, which reads the protected column COST.
    assert_eq!(
        analyst.metric(&of_orders("RAW_COST_SHARE")).access,
        Access::Denied
    );
    // ORDERS has no metric REVENUE: the base is the model metric REVENUE.
    assert_eq!(
        analyst.metric(&of_orders("REVENUE_SHARE")).access,
        Access::Granted
    );
    // ORDERS has no metric COST: the base is the model metric COST, which reads UNIT_COST.
    assert_eq!(
        analyst.metric(&of_orders("COST_SHARE")).access,
        Access::Denied
    );
}
