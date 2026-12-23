//! The restrictions that protect what each relationship of a model reads: its key columns at
//! both ends and, for a temporal relationship, its time fields (E2-4.2, E2-4.8, VAL-2.18).

use std::collections::{BTreeMap, BTreeSet};

use menura_model::internal_model::{FieldPath, InternalModel, NormalizedName, Relationship};
use menura_representations::bound_query::MetricPath;

use super::reads::{ReadItem, column_key};
use crate::restrictions::Restrictions;
use crate::role::Role;

/// For each relationship whose keys or time fields read a restricted field or source column,
/// the distinct role sets of those restrictions, ordered: the user may read every key of the
/// relationship when they hold a role of each set (SCY-3.1, SCY-3.1a). A relationship that
/// reads nothing restricted is absent.
pub(super) type RelationshipKeys = BTreeMap<NormalizedName, Vec<BTreeSet<Role>>>;

/// The [`RelationshipKeys`] of `model` under `restrictions`.
pub(super) fn relationship_keys(
    model: &InternalModel,
    restrictions: &Restrictions<ReadItem, MetricPath>,
) -> RelationshipKeys {
    let mut found = RelationshipKeys::new();
    for relationship in &model.parts().relationships {
        let guards: BTreeSet<&BTreeSet<Role>> = read_items(model, relationship)
            .iter()
            .filter_map(|item| restrictions.fields.get(item))
            .collect();
        if !guards.is_empty() {
            let guards = guards.into_iter().cloned().collect();
            found.insert(relationship.name.clone(), guards);
        }
    }
    found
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
