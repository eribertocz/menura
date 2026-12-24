//! The decisions E4 records for a SQL-form query with a join (SQJ-6.1, PLN-7.3): the
//! `Deduplicate` of each branch, the NULL groups of each paddable instance a dimension reads,
//! and the key branch.

use menura_contracts::types::common::Step;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::internal_model::{Dataset, InternalModel};
use menura_representations::bound_query::BoundJoins;
use menura_representations::paths::{BranchKind, Branches};

use super::relation_dataset;
use crate::ContextBranches;
use crate::error::PlanError;

/// The entries of E4 for a query with a join, in the order of PLN-7.3: one `E4-4.0e` entry per
/// branch of a measured instance, in branch order (SQJ-4.5), subject that instance, then those
/// of the branches of each context or window query of `contexts`, in the order of E4-8.8; one
/// `E4-4.1` entry per paddable instance a dimension reads, in text order; and one `SQJ-4.7`
/// entry when a key branch is added, subject the first relation. A context or window query
/// records no `E4-4.1` or `SQJ-4.7` entry of its own (SQJ-6.4).
pub(crate) fn entries(
    branches: &Branches,
    joins: &BoundJoins,
    contexts: &[ContextBranches<'_>],
) -> Vec<ExplanationEntry> {
    let mut entries = deduplications(branches, joins);
    for context in contexts {
        entries.extend(deduplications(context.branches, joins));
    }
    entries.extend(null_groups(joins));
    if branches
        .as_slice()
        .iter()
        .any(|branch| branch.kind == BranchKind::Keys)
    {
        entries.push(ExplanationEntry {
            code: "SQJ-4.7",
            step: Step::E4,
            subject: Subject::Relation(name(joins, 0)),
            decision: "adds group keys".to_owned(),
            reason: "every measured relation is paddable, so a key branch supplies every group \
                     of the joined rows"
                .to_owned(),
        });
    }
    entries
}

/// The exposed name of the relation at `position` of `joins`, as the query writes it.
fn name(joins: &BoundJoins, position: usize) -> String {
    joins
        .relations
        .get(position)
        .map_or_else(String::new, |relation| relation.written.clone())
}

/// One `E4-4.0e` entry per branch of a measured instance, in branch order.
fn deduplications(branches: &Branches, joins: &BoundJoins) -> Vec<ExplanationEntry> {
    let mut entries = Vec::new();
    for branch in branches.as_slice() {
        if let BranchKind::Relation { position } = branch.kind {
            entries.push(ExplanationEntry {
                code: "E4-4.0e",
                step: Step::E4,
                subject: Subject::Relation(name(joins, position)),
                decision: "deduplication by (group, row identity)".to_owned(),
                reason: "the query joins other relations and evaluates metrics through this one, \
                         so each of its rows counts once in each group it matches, and a padded \
                         row, which derives from none, counts in none"
                    .to_owned(),
            });
        }
    }
    entries
}

/// One `E4-4.1` entry per paddable instance a dimension reads, in text order.
fn null_groups(joins: &BoundJoins) -> Vec<ExplanationEntry> {
    let mut entries = Vec::new();
    let paddable = joins.paddable();
    for (position, padded) in paddable.iter().enumerate() {
        let read = joins
            .dimensions
            .iter()
            .any(|dimension| dimension.relation == Some(position));
        if *padded && read {
            entries.push(ExplanationEntry {
                code: "E4-4.1",
                step: Step::E4,
                subject: Subject::Relation(name(joins, position)),
                decision: "the plan can produce a NULL group".to_owned(),
                reason: "an outer join pads this relation: in a padded row its dimensions are \
                         NULL, and that group is kept"
                    .to_owned(),
            });
        }
    }
    entries
}

/// The datasets whose visible rows the query reads, in the visit order of SQJ-5.7: for each
/// branch, its measured instance's dataset (the first relation's for the key branch), then every
/// other relation of `FROM` in text order.
///
/// # Errors
///
/// An internal error for a relation whose dataset the model does not have.
pub(crate) fn policy_roots<'model>(
    branches: &Branches,
    joins: &BoundJoins,
    model: &'model InternalModel,
) -> Result<Vec<&'model Dataset>, PlanError> {
    let mut roots = Vec::new();
    for branch in branches.as_slice() {
        let first = match branch.kind {
            BranchKind::Relation { position } => position,
            BranchKind::Keys | BranchKind::Plain | BranchKind::SemiAdditive { .. } => 0,
        };
        roots.push(relation_dataset(joins, first, model)?);
        for position in (0..joins.relations.len()).filter(|position| *position != first) {
            roots.push(relation_dataset(joins, position, model)?);
        }
    }
    Ok(roots)
}
