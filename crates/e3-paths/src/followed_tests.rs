//! Unit tests of the relationships a join follows (SQJ-4.2), named after the rule they check.

use std::sync::Arc;

use menura_contracts::Sha256Hash;
use menura_model::expression::{BinaryOperator, Expression};
use menura_model::internal_model::{
    Descriptions, GraphEdge, InternalModel, ModelParts, Relationship, RelationshipGraph,
    SourceLocation,
};
use menura_representations::bound_query::{
    AuthorizedSubgraph, BoundJoin, BoundJoins, BoundQueryParts, BoundRelation, DatasetRule,
    RelationshipRule, SubgraphIndex, relation_reference,
};
use menura_representations::paths::FollowedRelationship;
use menura_representations::query_tree::{JoinSides, RelationJoinKind};

use crate::followed::followed_joins;
use crate::test_support::{at, name, query};

/// The relationship `BADGE_OWNER` from `BADGES.OWNER_ID` to `PEOPLE.ID`.
fn badge_owner() -> Relationship {
    Relationship {
        name: name("BADGE_OWNER"),
        from: name("BADGES"),
        to: name("PEOPLE"),
        from_columns: vec![name("OWNER_ID")],
        to_columns: vec![name("ID")],
        temporal: None,
        descriptions: Descriptions::default(),
        query_errors: Vec::new(),
        location: SourceLocation {
            pointer: "/semantic_model/0/relationships/0".to_owned(),
            line: 1,
            column: 1,
        },
    }
}

/// The model with `BADGE_OWNER` and its graph edges: from `BADGES` to `PEOPLE`, and back when
/// it is `OneToOne` (OSS-5.3).
fn badges_model(one_to_one: bool) -> InternalModel {
    let edge = |from: &str, to: &str| GraphEdge {
        relationship: name("BADGE_OWNER"),
        from: name(from),
        to: name(to),
        one_to_one,
    };
    let mut edges = vec![edge("BADGES", "PEOPLE")];
    if one_to_one {
        edges.push(edge("PEOPLE", "BADGES"));
    }
    let parts = ModelParts {
        name: name("SALES"),
        descriptions: Descriptions::default(),
        datasets: Vec::new(),
        relationships: vec![badge_owner()],
        graph: RelationshipGraph {
            edges,
            ..RelationshipGraph::default()
        },
        metrics: Vec::new(),
        security_context: None,
        summaries: Vec::new(),
        checks: Vec::new(),
        unusable: Vec::new(),
        warnings: Vec::new(),
    };
    let hash = Sha256Hash::try_from("0".repeat(64)).expect("a valid hash");
    InternalModel::new(parts, hash)
}

/// The relation `dataset` exposed as `exposed`, at position `index` of `FROM`.
fn relation(dataset: &str, exposed: &str, index: usize) -> BoundRelation {
    BoundRelation {
        dataset: name(dataset),
        name: name(exposed),
        written: exposed.to_owned(),
        origin: at(&format!("/query/relations/{index}")),
    }
}

/// `FROM PEOPLE P JOIN BADGES B ON B.OWNER_ID = P.ID`.
fn people_join_badges() -> BoundJoins {
    let reference = |relation: &str, field: &str| {
        Box::new(Expression::Reference(
            relation_reference(&name(relation), &name(field)).expect("names are not empty"),
        ))
    };
    BoundJoins {
        relations: vec![relation("PEOPLE", "P", 0), relation("BADGES", "B", 1)],
        joins: vec![BoundJoin {
            kind: RelationJoinKind::Inner,
            condition: Some(Expression::Binary {
                operator: BinaryOperator::Equal,
                left: reference("B", "OWNER_ID"),
                right: reference("P", "ID"),
            }),
            origin: at("/query/relations/1"),
            sides: JoinSides::chain(0),
        }],
        dimensions: Vec::new(),
        filter: None,
        metric_relations: Vec::new(),
    }
}

/// What the only join of `PEOPLE P JOIN BADGES B` follows over `model`, with both datasets and
/// `BADGE_OWNER` authorized.
fn followed(model: &InternalModel) -> Vec<FollowedRelationship> {
    followed_by_join(model, &people_join_badges())
        .into_iter()
        .flatten()
        .collect()
}

/// What each join of `joins` follows over `model`, with `BADGES`, `PEOPLE` and `TEAMS` and
/// `BADGE_OWNER` authorized.
fn followed_by_join(model: &InternalModel, joins: &BoundJoins) -> Vec<Vec<FollowedRelationship>> {
    let datasets =
        ["BADGES", "PEOPLE", "TEAMS"].map(|dataset| (name(dataset), DatasetRule::Authenticated));
    let rule = RelationshipRule {
        ends: Some((name("BADGES"), name("PEOPLE"))),
        guards: Vec::new(),
    };
    let index = SubgraphIndex::new(
        datasets,
        [(name("BADGE_OWNER"), rule)],
        &model.parts().graph,
    );
    let subgraph = AuthorizedSubgraph::of(Arc::new(index), []);
    let parts = BoundQueryParts {
        subgraph,
        joins: Some(joins.clone()),
        ..BoundQueryParts::default()
    };
    let query = query(Vec::new(), Vec::new(), parts);
    followed_joins(&query, joins, model)
        .into_iter()
        .map(|join| join.relationships)
        .collect()
}

fn badge_owner_followed(toward_one: bool) -> Vec<FollowedRelationship> {
    vec![FollowedRelationship {
        relationship: name("BADGE_OWNER"),
        earlier: 0,
        joined_is_from: true,
        toward_one,
        forward: false,
        joined: 1,
    }]
}

#[test]
fn sqj_4_2_a_join_from_the_one_side_of_a_many_to_one_relationship_is_not_toward_one() {
    assert_eq!(followed(&badges_model(false)), badge_owner_followed(false));
}

#[test]
fn sqj_4_2_a_join_from_either_side_of_a_one_to_one_relationship_is_toward_one() {
    assert_eq!(followed(&badges_model(true)), badge_owner_followed(true));
}

/// `FROM BADGES B JOIN (PEOPLE P CROSS JOIN TEAMS T) ON B.OWNER_ID = P.ID`.
fn badges_join_people_and_teams() -> BoundJoins {
    let reference = |relation: &str, field: &str| {
        Box::new(Expression::Reference(
            relation_reference(&name(relation), &name(field)).expect("names are not empty"),
        ))
    };
    BoundJoins {
        relations: vec![
            relation("BADGES", "B", 0),
            relation("PEOPLE", "P", 1),
            relation("TEAMS", "T", 2),
        ],
        joins: vec![
            BoundJoin {
                kind: RelationJoinKind::Inner,
                condition: Some(Expression::Binary {
                    operator: BinaryOperator::Equal,
                    left: reference("B", "OWNER_ID"),
                    right: reference("P", "ID"),
                }),
                origin: at("/query/relations/1"),
                sides: JoinSides {
                    left: 0..1,
                    right: 1..3,
                    comma: false,
                },
            },
            BoundJoin {
                kind: RelationJoinKind::Cross,
                condition: None,
                origin: at("/query/relations/2"),
                sides: JoinSides {
                    left: 1..2,
                    right: 2..3,
                    comma: false,
                },
            },
        ],
        dimensions: Vec::new(),
        filter: None,
        metric_relations: Vec::new(),
    }
}

#[test]
fn sqj_4_9_a_join_follows_a_relationship_to_a_relation_of_its_parenthesized_right_input() {
    let followed = followed_by_join(&badges_model(false), &badges_join_people_and_teams());
    let expected = vec![
        vec![FollowedRelationship {
            relationship: name("BADGE_OWNER"),
            earlier: 0,
            joined_is_from: false,
            toward_one: true,
            forward: false,
            joined: 1,
        }],
        Vec::new(),
    ];
    assert_eq!(followed, expected);
}

#[test]
fn sqj_4_9_a_join_follows_forward_only_when_its_right_input_is_one_relation() {
    let mut joins = badges_join_people_and_teams();
    joins.relations.truncate(2);
    joins.joins.truncate(1);
    if let Some(join) = joins.joins.first_mut() {
        join.sides = JoinSides::chain(0);
    }
    let followed = followed_by_join(&badges_model(false), &joins);
    assert!(
        followed.iter().flatten().all(|followed| followed.forward),
        "{followed:?}"
    );
    assert_eq!(followed.iter().flatten().count(), 1);
}
