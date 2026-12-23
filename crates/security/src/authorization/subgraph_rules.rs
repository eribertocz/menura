//! The rule of each dataset and relationship of the authorized subgraph (E2-4.8): the access
//! of a dataset (SCY-3), and the ends of a relationship with the restrictions that protect what
//! it reads, its key columns at both ends and, for a temporal relationship, its time fields
//! (E2-4.2, VAL-2.18).

use std::collections::BTreeSet;

use menura_model::internal_model::{
    AccessMode, Dataset, FieldPath, InternalModel, NormalizedName, Relationship, RoleName,
};
use menura_representations::bound_query::{
    DatasetRule, MetricPath, RelationshipRule, SubgraphIndex,
};

use super::reads::{ReadItem, column_key};
use crate::restrictions::Restrictions;
use crate::role::Role;

/// The [`SubgraphIndex`] of `model` under `restrictions`.
pub(super) fn subgraph_index(
    model: &InternalModel,
    restrictions: &Restrictions<ReadItem, MetricPath>,
) -> SubgraphIndex {
    let parts = model.parts();
    let datasets = parts
        .datasets
        .iter()
        .map(|dataset| (dataset.name.clone(), dataset_rule(dataset)));
    let relationships = parts.relationships.iter().map(|relationship| {
        let rule = RelationshipRule {
            ends: Some((relationship.from.clone(), relationship.to.clone())),
            guards: guards(model, relationship, restrictions),
        };
        (relationship.name.clone(), rule)
    });
    SubgraphIndex::new(datasets, relationships, &parts.graph)
}

/// The users `dataset` admits by its `access` (SCY-3): none without one (SCY-3.0) or when it is
/// `internal` (E2-4.6).
fn dataset_rule(dataset: &Dataset) -> DatasetRule {
    match dataset.access.as_ref().map(|access| &access.mode) {
        Some(AccessMode::Authenticated) => DatasetRule::Authenticated,
        Some(AccessMode::Roles(roles)) => DatasetRule::Roles(roles.clone()),
        Some(AccessMode::Internal) | None => DatasetRule::Denied,
    }
}

/// The distinct role sets of the restrictions that protect what `relationship` reads, ordered:
/// the user may read every key of the relationship when they hold a role of each set (SCY-3.1,
/// SCY-3.1a).
fn guards(
    model: &InternalModel,
    relationship: &Relationship,
    restrictions: &Restrictions<ReadItem, MetricPath>,
) -> Vec<Vec<RoleName>> {
    let guards: BTreeSet<&BTreeSet<Role>> = read_items(model, relationship)
        .iter()
        .filter_map(|item| restrictions.fields.get(item))
        .collect();
    guards
        .into_iter()
        .map(|roles| {
            roles
                .iter()
                .map(|role| RoleName::new(role.as_str()))
                .collect()
        })
        .collect()
}

/// What `relationship` reads: each key column of its `from` and `to` datasets, as a field when
/// the dataset has a field of that name and as a source column otherwise (E2-4.2), then the
/// `from_time` of `from` and the `valid_from` and `valid_to` of its population on `to` for a
/// temporal relationship (VAL-2.18).
fn read_items(model: &InternalModel, relationship: &Relationship) -> Vec<ReadItem> {
    let mut columns: Vec<(&NormalizedName, &NormalizedName)> = Vec::new();
    columns.extend(
        relationship
            .from_columns
            .iter()
            .map(|column| (&relationship.from, column)),
    );
    columns.extend(
        relationship
            .to_columns
            .iter()
            .map(|column| (&relationship.to, column)),
    );
    if let Some(range) = model.temporal_range(relationship) {
        columns.push((&relationship.from, range.from_time));
        columns.push((&relationship.to, range.valid_from));
        columns.push((&relationship.to, range.valid_to));
    }
    columns
        .into_iter()
        .map(|(dataset, column)| read_item(model, dataset, column))
        .collect()
}

/// The item `column` of `dataset` reads: the field of that name, or the source column.
fn read_item(model: &InternalModel, dataset: &NormalizedName, column: &NormalizedName) -> ReadItem {
    let is_field = model
        .dataset(dataset)
        .is_some_and(|found| found.field(column).is_some());
    if is_field {
        ReadItem::Field(FieldPath {
            dataset: dataset.clone(),
            field: column.clone(),
        })
    } else {
        ReadItem::Column(column_key(dataset, column))
    }
}
