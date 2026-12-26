//! The row policies that read an unusable field in their condition (E0-4.2a): each makes its
//! dataset unusable (`E0H-01`), because its predicate cannot be built (P9).

use menura_model::internal_model::NormalizedName;

use super::ModelInput;
use super::located::written;
use super::trees::parse;
use super::usability::read_names;
use crate::expressions::ExpressionPlace;
use crate::outline::ModelOutline;
use crate::pointer::JsonPointer;

/// Every row policy of `input` whose condition reads a field that `is_usable` rejects, as the
/// pointer of its dataset and its normalized name, in document order.
pub(super) fn policies_reading_unusable_fields<'model>(
    input: &'model ModelInput<'_, '_>,
    model: &ModelOutline<'_>,
    is_usable: impl Fn(&JsonPointer) -> bool,
) -> Vec<(&'model JsonPointer, NormalizedName)> {
    input
        .extensions
        .security
        .policies
        .iter()
        .filter(|policy| {
            let Some(dataset) = model
                .datasets
                .iter()
                .find(|dataset| dataset.pointer == policy.dataset)
            else {
                return false;
            };
            let Ok(condition) = parse(&policy.condition, ExpressionPlace::Extension) else {
                return false;
            };
            read_names(&condition)
                .references
                .iter()
                .filter(|(qualifier, _)| qualifier.is_none())
                .filter_map(|(_, name)| dataset.field(name))
                .any(|field| !is_usable(&field.pointer))
        })
        .map(|policy| (&policy.dataset, written(&policy.name)))
        .collect()
}
