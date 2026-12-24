//! The `additivity` member of a described metric (DSC-3.13).

use menura_contracts::types::descriptions::{MetricAdditivity, MetricKind};
use menura_model::internal_model::{Additivity, DeclaredAdditivity, FieldPath, Metric};

use crate::compile::InternalError;

use super::listing::Listing;
use super::metrics::kind;

/// The additivity the compiler applies to `metric`, as E0.g recorded it (E0G-4), never deduced
/// again: `non_additive` for every `derived` and `context` metric, and for a `base` metric the
/// recorded additivity, with the declared `over` of a semi-additive one.
///
/// # Errors
///
/// An [`InternalError`] when E0 kept a listed metric without its classification, or a
/// semi-additive one without its `semi_additive` declaration (E0G-4.3), or when `listing`
/// does not list its `over`, which the metric reads and so is authorized with it (SCY-5.1.8).
pub(super) fn additivity(
    metric: &Metric,
    listing: &Listing<'_>,
) -> Result<MetricAdditivity, InternalError> {
    if kind(metric) != MetricKind::Base {
        return Ok(MetricAdditivity::NonAdditive);
    }
    let classification = metric
        .classification
        .as_ref()
        .ok_or_else(|| InternalError::new("E0", "a listed metric has no classification (E0G-6)"))?;
    match classification.additivity {
        Additivity::Additive => Ok(MetricAdditivity::Additive),
        Additivity::NonAdditive => Ok(MetricAdditivity::NonAdditive),
        Additivity::SemiAdditive => Ok(MetricAdditivity::SemiAdditive {
            over: listed_over(declared_over(metric)?, listing)?,
        }),
    }
}

/// The `over` field of the `semi_additive` declaration of `metric` (ADD-3.2).
fn declared_over(metric: &Metric) -> Result<&FieldPath, InternalError> {
    match &metric.declared_additivity {
        Some(DeclaredAdditivity::SemiAdditive(keys)) => Ok(&keys.over),
        _ => Err(InternalError::new(
            "E0",
            "a semi-additive metric has no semi_additive declaration (E0G-4.3)",
        )),
    }
}

/// The field reference of `over`, written as a field reference of `datasets` (DSC-3.4).
///
/// # Errors
///
/// An [`InternalError`] when `listing` does not list it.
fn listed_over(over: &FieldPath, listing: &Listing<'_>) -> Result<String, InternalError> {
    if listing.lists_field(over) {
        Ok(format!("{}.{}", over.dataset.as_str(), over.field.as_str()))
    } else {
        Err(InternalError::new(
            "E2",
            "a listed semi-additive metric reads an over field that is not listed (SCY-5.1.8)",
        ))
    }
}
