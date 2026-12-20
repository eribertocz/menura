//! The decisions E3 records in the explanation (PLN-7.3): the `paths` entries of the query it
//! accepted (E3-3.3), and in a SQL-form query with a join, each join with the relationships it
//! follows (SQJ-4.2, SQJ-6.1).

use menura_contracts::types::common::Step;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_representations::bound_query::{BoundJoins, BoundQuery};
use menura_representations::paths::{Branches, FollowedJoin};

/// The entries of E3 for `query`, whose `branches` [`crate::resolve_paths`] built: one
/// `E3-3.3` entry per `paths` entry, in query order, then, in a query with a join, one `SQJ-4.2`
/// entry per join, in text order. A `paths` entry that E3 does not accept fails compilation
/// (`E3-01`), so every entry of a compiled query is accepted.
#[must_use]
pub fn explanation(query: &BoundQuery, branches: &Branches) -> Vec<ExplanationEntry> {
    let mut entries: Vec<ExplanationEntry> = query
        .paths()
        .iter()
        .map(|path| ExplanationEntry {
            code: "E3-3.3",
            step: Step::E3,
            subject: Subject::Path {
                from: path.from().clone(),
                to: path.to().clone(),
            },
            decision: "path chosen by the query".to_owned(),
            reason: "the query names the path, which chains correctly from a home dataset to a \
                     dataset a branch needs"
                .to_owned(),
        })
        .collect();
    if let Some(joins) = query.joins() {
        entries.extend(join_entries(joins, branches.joins()));
    }
    entries
}

/// The part of the reason of a `SQJ-4.2` entry that names the relationships `follows`, each
/// with its direction, or states that the join follows none.
fn follows_text(follows: &[menura_representations::paths::FollowedRelationship]) -> String {
    if follows.is_empty() {
        return "it follows no relationship".to_owned();
    }
    let each: Vec<String> = follows
        .iter()
        .map(|followed| {
            format!(
                "{} {}",
                followed.relationship.as_str(),
                followed.direction()
            )
        })
        .collect();
    format!("it follows {}", each.join(", "))
}

/// The `SQJ-4.2` entry of each join of `joins`, in text order: its kind, the relationships it
/// follows with their direction, and the relations it pads; never its `ON` condition (SQJ-6.1,
/// PLN-4.2).
fn join_entries(joins: &BoundJoins, followed: &[FollowedJoin]) -> Vec<ExplanationEntry> {
    let names: Vec<&str> = joins
        .relations
        .iter()
        .map(|relation| relation.written.as_str())
        .collect();
    joins
        .joins
        .iter()
        .enumerate()
        .map(|(index, join)| {
            let joined = index + 1;
            let follows = follows_text(
                followed
                    .get(index)
                    .map(|followed| followed.relationships.as_slice())
                    .unwrap_or_default(),
            );
            let mut padded: Vec<&str> = Vec::new();
            if join.kind.pads_earlier() {
                padded.extend(names.iter().take(joined));
            }
            if join.kind.pads_joined() {
                padded.extend(names.get(joined));
            }
            let pads = if padded.is_empty() {
                "pads no relation".to_owned()
            } else {
                format!("pads {}", padded.join(", "))
            };
            ExplanationEntry {
                code: "SQJ-4.2",
                step: Step::E3,
                subject: Subject::Relation(
                    names.get(joined).copied().unwrap_or_default().to_owned(),
                ),
                decision: join.kind.name().to_owned(),
                reason: format!("{follows}, and {pads}"),
            }
        })
        .collect()
}
