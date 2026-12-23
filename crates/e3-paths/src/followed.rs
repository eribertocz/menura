//! The relationships each join of a SQL-form query follows (SQJ-4.2).

use std::collections::BTreeSet;

use menura_model::expression::{BinaryOperator, Expression, Reference};
use menura_model::internal_model::{InternalModel, NormalizedName, Relationship};
use menura_representations::bound_query::{BoundJoins, BoundQuery};
use menura_representations::paths::{FollowedJoin, FollowedRelationship};

/// What each join of `joins` follows, in text order: among the usable, authorized relationships
/// of `query` that are not temporal (E2-4.8), those whose column pairs its `ON` condition
/// equates between the joined relation and one earlier relation (SQJ-4.2).
pub(crate) fn followed_joins(
    query: &BoundQuery,
    joins: &BoundJoins,
    model: &InternalModel,
) -> Vec<FollowedJoin> {
    let paddable = joins.paddable();
    let candidates = candidates(query, joins, model);
    joins
        .joins
        .iter()
        .enumerate()
        .map(|(index, join)| {
            let joined = index + 1;
            let equalities = join
                .condition
                .as_ref()
                .map(|condition| equalities(condition, joins))
                .unwrap_or_default();
            let mut relationships: Vec<FollowedRelationship> = candidates
                .iter()
                .filter_map(|relationship| {
                    let roles = Roles {
                        joined,
                        joins,
                        equalities: &equalities,
                    };
                    let (a, b) = roles.matching(relationship)?;
                    let earlier = if a == joined { b } else { a };
                    // E0 stores every relationship with its many side as `from`, a written
                    // `OneToMany` one with its sides exchanged, so it always has the edge from
                    // `from` to `to` (E0E-2.2, OSS-5.3); only a `OneToOne` one also has the edge
                    // from `to` to `from`.
                    let toward_one = b == joined || one_to_one(query, model, relationship);
                    let forward = b == joined && !paddable.get(a).copied().unwrap_or(true);
                    Some(FollowedRelationship {
                        relationship: relationship.name.clone(),
                        earlier,
                        joined_is_from: a == joined,
                        toward_one,
                        forward,
                    })
                })
                .collect();
            relationships.sort();
            FollowedJoin { relationships }
        })
        .collect()
}

/// The usable, authorized relationships of `query` that are not temporal and lead from the
/// dataset of one relation of `joins` to the dataset of another, ordered by name: the only
/// ones a join can follow (E2-4.8, SQJ-4.2). Only the relationships leaving those datasets are
/// read (R13).
fn candidates<'model>(
    query: &BoundQuery,
    joins: &BoundJoins,
    model: &'model InternalModel,
) -> Vec<&'model Relationship> {
    let datasets: BTreeSet<&NormalizedName> = joins
        .relations
        .iter()
        .map(|relation| &relation.dataset)
        .collect();
    let subgraph = query.subgraph();
    let names: BTreeSet<&NormalizedName> = datasets
        .iter()
        .flat_map(|dataset| subgraph.relationships_from(dataset))
        .collect();
    names
        .into_iter()
        .filter_map(|name| model.relationship(name))
        .filter(|relationship| relationship.temporal.is_none())
        .filter(|relationship| datasets.contains(&relationship.to))
        .collect()
}

/// One top-level `AND` conjunct `x.f = y.t` of an `ON` condition in relation form: the
/// relation and field of each side.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Equality {
    left: (usize, NormalizedName),
    right: (usize, NormalizedName),
}

/// The top-level `AND` conjuncts of `condition` that equate two field references, each side
/// with the position of its relation in `joins`.
fn equalities(condition: &Expression, joins: &BoundJoins) -> Vec<Equality> {
    let mut found = Vec::new();
    let mut pending = vec![condition];
    while let Some(expression) = pending.pop() {
        match expression {
            Expression::Binary {
                operator: BinaryOperator::And,
                left,
                right,
            } => {
                pending.push(right);
                pending.push(left);
            }
            Expression::Binary {
                operator: BinaryOperator::Equal,
                left,
                right,
            } => {
                if let (Expression::Reference(left), Expression::Reference(right)) =
                    (left.as_ref(), right.as_ref())
                    && let (Some(left), Some(right)) = (side(left, joins), side(right, joins))
                {
                    found.push(Equality { left, right });
                }
            }
            _ => {}
        }
    }
    found
}

/// The relation and field a relation-form reference reads.
fn side(reference: &Reference, joins: &BoundJoins) -> Option<(usize, NormalizedName)> {
    let relation = joins.relation_named(reference.qualifier.as_ref()?.text())?;
    Some((relation, NormalizedName::new(reference.name.text())))
}

/// The roles a join may give the relations of a relationship (SQJ-4.2).
struct Roles<'input> {
    /// The position of the joined relation.
    joined: usize,
    joins: &'input BoundJoins,
    equalities: &'input [Equality],
}

impl Roles<'_> {
    /// The positions of the relations `a`, whose dataset is the relationship's `from`, and `b`,
    /// whose dataset is its `to`, when one of them is the joined relation, the other an earlier
    /// relation, and every column pair is equated between them. The joined relation as `b` is
    /// tried first.
    fn matching(&self, relationship: &Relationship) -> Option<(usize, usize)> {
        let dataset = |position: usize| {
            self.joins
                .relations
                .get(position)
                .map(|relation| &relation.dataset)
        };
        (0..self.joined)
            .flat_map(|earlier| [(earlier, self.joined), (self.joined, earlier)])
            .find(|&(a, b)| {
                dataset(a) == Some(&relationship.from)
                    && dataset(b) == Some(&relationship.to)
                    && self.pairs_equated(relationship, a, b)
            })
    }

    /// Whether every column pair (f, t) of `relationship` has a conjunct `a.f = b.t` or
    /// `b.t = a.f`.
    fn pairs_equated(&self, relationship: &Relationship, a: usize, b: usize) -> bool {
        relationship
            .from_columns
            .iter()
            .zip(&relationship.to_columns)
            .all(|(from, to)| {
                let a_side = (a, from.clone());
                let b_side = (b, to.clone());
                self.equalities.iter().any(|equality| {
                    (equality.left == a_side && equality.right == b_side)
                        || (equality.left == b_side && equality.right == a_side)
                })
            })
    }
}

/// Whether the authorized `relationship` also has an edge from its `to` to its `from`: a
/// `OneToOne` relationship, whose graph has an edge in each direction (OSS-5.3). Only the edges
/// of `relationship` are read (R13); each joins its two datasets, so an edge that leaves its
/// `to` arrives at its `from`.
fn one_to_one(query: &BoundQuery, model: &InternalModel, relationship: &Relationship) -> bool {
    query
        .subgraph()
        .edges_of(&model.parts().graph, &relationship.name)
        .any(|edge| edge.from == relationship.to)
}
