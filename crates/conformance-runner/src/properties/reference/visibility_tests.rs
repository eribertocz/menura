//! Tests of the reference evaluation of V(D): propagation, NULL keys, cycles and several
//! relationships to one dataset.

use super::*;
use crate::properties::input::{
    Condition, Dataset, Field, FieldKind, Operator, Policy, Query, SecurityContext,
};

fn field(name: &str) -> Field {
    Field {
        name: name.to_owned(),
        kind: FieldKind::Integer,
        nullable: name != "id",
    }
}

/// A dataset whose rows are `(id, values...)` over the fields `id` and `fields`.
fn dataset(name: &str, fields: &[&str], rows: &[&[Option<i64>]]) -> Dataset {
    let mut all = vec![field("id")];
    all.extend(fields.iter().map(|name| field(name)));
    Dataset {
        name: name.to_owned(),
        fields: all,
        rows: rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|value| value.map_or(Value::Null, Value::Integer))
                    .collect()
            })
            .collect(),
        policies: Vec::new(),
    }
}

/// A policy without roles keeping the rows whose `field` equals `value`.
fn keep(field: &str, value: i64) -> Policy {
    Policy {
        name: format!("keep_{field}_{value}"),
        condition: Condition::Literal {
            field: field.to_owned(),
            operator: Operator::Equal,
            literal: Value::Integer(value),
        },
        roles: Vec::new(),
        exempt_roles: Vec::new(),
    }
}

fn edge(name: &str, from: &str, from_field: &str, to: &str) -> Relationship {
    Relationship {
        name: name.to_owned(),
        from: from.to_owned(),
        from_field: from_field.to_owned(),
        to: to.to_owned(),
    }
}

fn input(datasets: Vec<Dataset>, relationships: Vec<Relationship>) -> InputSet {
    InputSet {
        datasets,
        relationships,
        metrics: Vec::new(),
        roles: Vec::new(),
        attributes: Vec::new(),
        context: SecurityContext {
            roles: Vec::new(),
            attributes: Vec::new(),
        },
        query: Query::Sql {
            dataset: String::new(),
            group_by: Vec::new(),
            metrics: Vec::new(),
        },
    }
}

#[test]
fn e4_6_5a_a_row_is_visible_only_with_a_visible_related_row_and_never_with_a_null_key() {
    let mut stores = dataset(
        "stores",
        &["region"],
        &[&[Some(1), Some(1)], &[Some(2), Some(2)]],
    );
    stores.policies.push(keep("region", 1));
    let customers = dataset(
        "customers",
        &["store"],
        &[
            &[Some(10), Some(1)],
            &[Some(11), Some(2)],
            &[Some(12), None],
            &[Some(13), Some(99)],
        ],
    );
    let model = input(
        vec![stores, customers],
        vec![edge("customers_stores", "customers", "store", "stores")],
    );
    assert_eq!(visible_rows(&model, "stores"), [0]);
    assert_eq!(visible_rows(&model, "customers"), [0]);
}

#[test]
fn e4_6_5_a_relationship_to_an_ungoverned_dataset_is_not_followed() {
    let stores = dataset("stores", &["region"], &[&[Some(1), Some(1)]]);
    let customers = dataset(
        "customers",
        &["store"],
        &[&[Some(10), None], &[Some(11), Some(5)]],
    );
    let model = input(
        vec![stores, customers],
        vec![edge("customers_stores", "customers", "store", "stores")],
    );
    assert_eq!(visible_rows(&model, "customers"), [0, 1]);
}

#[test]
fn e4_6_5_propagation_follows_chains_to_a_dataset_that_reaches_a_policy() {
    let mut regions = dataset(
        "regions",
        &["code"],
        &[&[Some(1), Some(1)], &[Some(2), Some(2)]],
    );
    regions.policies.push(keep("code", 2));
    let stores = dataset(
        "stores",
        &["region"],
        &[&[Some(1), Some(1)], &[Some(2), Some(2)]],
    );
    let orders = dataset(
        "orders",
        &["store"],
        &[&[Some(100), Some(1)], &[Some(101), Some(2)]],
    );
    let model = input(
        vec![regions, stores, orders],
        vec![
            edge("orders_stores", "orders", "store", "stores"),
            edge("stores_regions", "stores", "region", "regions"),
        ],
    );
    assert_eq!(visible_rows(&model, "orders"), [1]);
}

#[test]
fn e4_6_5b_a_relationship_back_to_the_chain_is_not_followed() {
    let mut teams = dataset(
        "teams",
        &["lead", "region"],
        &[
            &[Some(1), Some(10), Some(1)],
            &[Some(2), Some(20), Some(2)],
            &[Some(3), None, Some(1)],
        ],
    );
    teams.policies.push(keep("region", 1));
    let people = dataset(
        "people",
        &["team"],
        &[
            &[Some(10), Some(1)],
            &[Some(20), Some(2)],
            &[Some(30), Some(1)],
            &[Some(40), Some(3)],
        ],
    );
    let model = input(
        vec![teams, people],
        vec![
            edge("people_teams", "people", "team", "teams"),
            edge("teams_leads", "teams", "lead", "people"),
        ],
    );
    // V(teams): its own policy keeps teams 1 and 3; team 3 has a NULL lead, and people is
    // governed (it reaches teams), so team 3 is hidden. Inside V(teams), V(people) does not
    // follow people_teams back to teams.
    assert_eq!(visible_rows(&model, "teams"), [0]);
    // V(people): V(teams) at chain [people, teams] does not follow teams_leads back to
    // people, so it keeps teams 1 and 3, NULL lead included; person 20 of team 2 is hidden.
    assert_eq!(visible_rows(&model, "people"), [0, 2, 3]);
}

#[test]
fn e4_6_6_a_row_must_be_visible_along_each_relationship_to_the_same_dataset() {
    let mut places = dataset(
        "places",
        &["open"],
        &[&[Some(1), Some(1)], &[Some(2), Some(0)]],
    );
    places.policies.push(keep("open", 1));
    let trips = dataset(
        "trips",
        &["origin", "destination"],
        &[
            &[Some(1), Some(1), Some(1)],
            &[Some(2), Some(1), Some(2)],
            &[Some(3), Some(1), None],
        ],
    );
    let model = input(
        vec![places, trips],
        vec![
            edge("trips_destination", "trips", "destination", "places"),
            edge("trips_origin", "trips", "origin", "places"),
        ],
    );
    assert_eq!(visible_rows(&model, "trips"), [0]);
}

#[test]
fn t6_the_reduced_input_set_keeps_only_visible_rows() {
    let mut stores = dataset(
        "stores",
        &["region"],
        &[&[Some(1), Some(1)], &[Some(2), Some(2)]],
    );
    stores.policies.push(keep("region", 2));
    let model = input(vec![stores], Vec::new());
    let reduced = reduced_input_set(&model);
    assert_eq!(
        reduced.datasets[0].rows,
        [vec![Value::Integer(2), Value::Integer(2)]]
    );
    assert_eq!(reduced.datasets[0].policies.len(), 1);
}
