//! E2-4.1, E2-4.2 and E2-4.8 as the per-model index decides them: what the keys and time
//! fields of a relationship read, and the dataset of a metric's population.

use menura_model::internal_model::{
    DeclaredAdditivity, FieldPath, InternalModel, NullHandling, PartialPeriod, Population,
    PopulationMode, Relationship, Selection, SemiAdditive, SnapshotAggregation, SourceLocation,
    TemporalJoin, ValidToBound,
};
use menura_representations::bound_query::MetricPath;

use super::test_model::{model, name, user};
use super::{Authorization, AuthorizationIndex};

/// Whether a user holding `roles` may read every key of the relationship `relationship`.
fn keys_readable(model: &InternalModel, roles: &[&str], relationship: &str) -> bool {
    let index = AuthorizationIndex::new(model);
    Authorization::new(model, &index, &user(roles)).relationship_keys(&name(relationship))
}

/// [`model`] with `change` applied to its parts.
fn changed(change: impl FnOnce(&mut menura_model::internal_model::ModelParts)) -> InternalModel {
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
            .find(|relationship| relationship.name == name("ORDERS_TO_SECRETS"))
            .expect("the fixture relationship");
        keyed.from_columns = vec![name("UNIT_COST")];
    });
    assert!(!keys_readable(&model, &["analyst"], "ORDERS_TO_SECRETS"));
    assert!(keys_readable(&model, &["admin"], "ORDERS_TO_SECRETS"));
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
fn e2_4_8_a_relationship_the_model_does_not_hold_reads_nothing_restricted() {
    assert!(keys_readable(
        &model(),
        &["analyst"],
        "NO_SUCH_RELATIONSHIP"
    ));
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
