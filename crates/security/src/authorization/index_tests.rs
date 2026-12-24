//! E2-4.1, E2-4.2, E2-4.3 and E2-4.8 as the per-model index decides them: the relationships
//! of the authorized subgraph by their ends, keys and time fields, the dataset of a metric's
//! population, and what each metric reads (SCY-3.1a, SCY-5.1.8).

use menura_contracts::types::audit_record::Access;
use menura_model::expression::Expression;
use menura_model::internal_model::{
    Dataset, DeclaredAdditivity, DerivedMetric, FieldPath, InternalModel, Metric, ModelParts,
    NullHandling, PartialPeriod, Population, PopulationMode, Relationship, Selection, SemiAdditive,
    SnapshotAggregation, SourceLocation, TemporalJoin, ValidToBound,
};
use menura_representations::bound_query::MetricPath;

use super::test_model::{metric, model, model_with, name, reference, sum, user};
use super::{Authorization, AuthorizationIndex};

/// Whether the relationship `relationship` is in the authorized subgraph of a user holding
/// `roles`: both its ends are authorized and the user may read its keys (E2-4.8).
fn keys_readable(model: &InternalModel, roles: &[&str], relationship: &str) -> bool {
    let index = AuthorizationIndex::new(model);
    Authorization::new(model, &index, &user(roles))
        .subgraph()
        .contains_relationship(&name(relationship))
}

/// [`model`] with `change` applied to its parts.
fn changed(change: impl FnOnce(&mut ModelParts)) -> InternalModel {
    let source = model();
    let mut parts = source.parts().clone();
    change(&mut parts);
    InternalModel::new(parts, source.hash().clone())
}

fn location() -> SourceLocation {
    SourceLocation {
        pointer: String::new(),
        line: 1,
        column: 1,
    }
}

/// A `validity` population `VERSIONS` of `CUSTOMERS`, valid from `CUSTOMER_ID` to
/// `CUSTOMER_ID`: only the names of its fields matter here.
fn versions() -> Population {
    Population {
        name: name("VERSIONS"),
        entity: vec![name("CUSTOMER_ID")],
        mode: PopulationMode::Validity {
            valid_from: name("CUSTOMER_ID"),
            valid_to: name("CUSTOMER_ID"),
            partial_period: PartialPeriod::AnyDay,
            valid_to_bound: ValidToBound::Inclusive,
            open_end: None,
        },
        required_when: None,
        location: location(),
    }
}

/// `ORDERS_TO_CUSTOMERS` made temporal, with `from_time` as its time field of `ORDERS`.
fn temporal_from(from_time: &str) -> InternalModel {
    changed(|parts| {
        let customers = parts
            .datasets
            .iter_mut()
            .find(|dataset| dataset.name == name("CUSTOMERS"))
            .expect("the fixture dataset");
        customers.populations.push(versions());
        let relationship: &mut Relationship = parts
            .relationships
            .iter_mut()
            .find(|relationship| relationship.name == name("ORDERS_TO_CUSTOMERS"))
            .expect("the fixture relationship");
        relationship.temporal = Some(TemporalJoin {
            from_time: name(from_time),
            population: name("VERSIONS"),
        });
    })
}

#[test]
fn e2_4_2_a_key_column_that_is_not_a_field_guards_its_relationship() {
    let model = model();
    assert!(!keys_readable(&model, &["analyst"], "ORDERS_BY_COST"));
    assert!(keys_readable(&model, &["admin"], "ORDERS_BY_COST"));
    assert!(keys_readable(&model, &["analyst"], "ORDERS_TO_CUSTOMERS"));
}

#[test]
fn e2_4_2_a_restricted_key_field_guards_its_relationship() {
    let model = changed(|parts| {
        let keyed = parts
            .relationships
            .iter_mut()
            .find(|relationship| relationship.name == name("ORDERS_TO_CUSTOMERS"))
            .expect("the fixture relationship");
        keyed.from_columns = vec![name("UNIT_COST")];
    });
    assert!(!keys_readable(&model, &["analyst"], "ORDERS_TO_CUSTOMERS"));
    assert!(keys_readable(&model, &["admin"], "ORDERS_TO_CUSTOMERS"));
}

#[test]
fn e2_4_8_the_time_field_of_a_temporal_relationship_guards_it() {
    let restricted = temporal_from("UNIT_COST");
    assert!(!keys_readable(
        &restricted,
        &["analyst"],
        "ORDERS_TO_CUSTOMERS"
    ));
    assert!(keys_readable(
        &restricted,
        &["admin"],
        "ORDERS_TO_CUSTOMERS"
    ));
    let open = temporal_from("AMOUNT");
    assert!(keys_readable(&open, &["analyst"], "ORDERS_TO_CUSTOMERS"));
}

#[test]
fn e2_4_8_a_relationship_is_authorized_only_when_both_ends_are() {
    let model = model();
    assert!(!keys_readable(&model, &["analyst"], "ORDERS_TO_SECRETS"));
    assert!(keys_readable(&model, &["admin"], "ORDERS_TO_SECRETS"));
    assert!(!keys_readable(&model, &["admin"], "NO_SUCH_RELATIONSHIP"));
}

#[test]
fn e2_4_1_a_semi_additive_metric_uses_the_dataset_of_its_population() {
    let model = changed(|parts| {
        for dataset in &mut parts.datasets {
            if dataset.name == name("CUSTOMERS") {
                dataset.populations.push(versions());
            }
            if dataset.name == name("ORDERS") {
                let balance = &mut dataset.metrics[0];
                balance.declared_additivity =
                    Some(DeclaredAdditivity::SemiAdditive(SemiAdditive {
                        over: FieldPath {
                            dataset: name("ORDERS"),
                            field: name("AMOUNT"),
                        },
                        entity: Vec::new(),
                        aggregation: SnapshotAggregation::Last(Selection::GlobalPeriod),
                        nulls: NullHandling::Keep,
                        snapshot_grain: None,
                        population: Some(name("VERSIONS")),
                        missing: None,
                        unexpected: None,
                    }));
            }
        }
    });
    let index = AuthorizationIndex::new(&model);
    let authorization = Authorization::new(&model, &index, &user(&["analyst"]));
    let balance = MetricPath::Dataset {
        dataset: name("ORDERS"),
        metric: name("RAW_AMOUNT"),
    };
    assert_eq!(
        authorization.metric_datasets(&balance),
        vec![name("CUSTOMERS"), name("ORDERS")]
    );
}

/// The dataset `ORDERS` of `parts`.
fn orders_of(parts: &mut ModelParts) -> &mut Dataset {
    parts
        .datasets
        .iter_mut()
        .find(|dataset| dataset.name == name("ORDERS"))
        .expect("the fixture dataset")
}

/// [`model`] with the dataset metrics `extra` added to `ORDERS`, ordered by name.
fn with_orders_metrics(extra: Vec<Metric>) -> InternalModel {
    changed(|parts| {
        let orders = orders_of(parts);
        orders.metrics.extend(extra);
        orders
            .metrics
            .sort_by(|left, right| left.name.cmp(&right.name));
    })
}

/// The access an analyst, then an admin, gets to the metric `path` of `model`.
fn metric_access(model: &InternalModel, path: &MetricPath) -> [Access; 2] {
    let index = AuthorizationIndex::new(model);
    [&["analyst"], &["admin"]].map(|roles| {
        Authorization::new(model, &index, &user(roles))
            .metric(path)
            .access
    })
}

fn of_orders(metric: &str) -> MetricPath {
    MetricPath::Dataset {
        dataset: name("ORDERS"),
        metric: name(metric),
    }
}

#[test]
fn e2_4_2_a_key_column_that_no_metric_reads_is_still_protected_by_its_column() {
    // Without RAW_COST, no metric reads the source column COST directly: only the key of
    // ORDERS_BY_COST does, and UNIT_COST, restricted to admin, reads the same column.
    let model = changed(|parts| {
        orders_of(parts)
            .metrics
            .retain(|metric| metric.name != name("RAW_COST"));
    });
    assert!(!keys_readable(&model, &["analyst"], "ORDERS_BY_COST"));
    assert!(keys_readable(&model, &["admin"], "ORDERS_BY_COST"));
}

#[test]
fn e2_4_3_a_dataset_metric_reads_a_field_it_qualifies_with_its_dataset() {
    // `orders.unit_cost` is the field UNIT_COST, restricted to admin, not a source column of
    // that name; `orders.amount` is the unrestricted field AMOUNT.
    let model = with_orders_metrics(vec![
        metric("QUALIFIED_AMOUNT", sum(Some("orders"), "amount")),
        metric("QUALIFIED_COST", sum(Some("orders"), "unit_cost")),
    ]);
    assert_eq!(
        metric_access(&model, &of_orders("QUALIFIED_COST")),
        [Access::Denied, Access::Granted]
    );
    assert_eq!(
        metric_access(&model, &of_orders("QUALIFIED_AMOUNT")),
        [Access::Granted, Access::Granted]
    );
}

#[test]
fn e2_4_3_a_derived_metric_reads_the_dataset_metric_its_formula_names() {
    // `AGG(orders.raw_cost)` names the dataset metric RAW_COST of ORDERS, which reads the
    // protected column COST (DER-5.1.2): the derived metric takes its restriction and dataset.
    let mut derived = metric(
        "COST_OF_ORDERS",
        Expression::MetricAggregate(reference(Some("orders"), "raw_cost")),
    );
    derived.derived = Some(DerivedMetric {
        inputs: vec![name("RAW_COST")],
        on_division_by_zero: None,
    });
    let model = model_with(vec![derived]);
    let path = MetricPath::SemanticModel(name("COST_OF_ORDERS"));
    assert_eq!(
        metric_access(&model, &path),
        [Access::Denied, Access::Granted]
    );
    let index = AuthorizationIndex::new(&model);
    assert_eq!(
        Authorization::new(&model, &index, &user(&["admin"])).metric_datasets(&path),
        vec![name("ORDERS")]
    );
}
