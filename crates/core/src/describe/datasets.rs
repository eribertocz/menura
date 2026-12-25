//! The `datasets` member of a description (DSC-2, DSC-3.8, DSC-3.11).

use menura_contracts::Sha256Hash;
use menura_contracts::compare_names;
use menura_contracts::types::common::{Grain, LogicalType};
use menura_contracts::types::descriptions::{DescribedDataset, DescribedField};
use menura_model::internal_model::{Dataset, Field};

use crate::compile::InternalError;

use super::ai_context::ai_context;
use super::listing::{ListedDataset, Listing};
use super::metadata::{business, dataset_business, id};

/// Every grain a date or timestamp field accepts, in the order DSC-3.8 lists them.
const TIME_GRAINS: [Grain; 5] = [
    Grain::Day,
    Grain::Week,
    Grain::Month,
    Grain::Quarter,
    Grain::Year,
];

/// The listed datasets of `listing`, ordered by name, in the model of `model_hash`.
///
/// # Errors
///
/// An [`InternalError`] when the internal model keeps business metadata of a shape E0 rejects.
pub(super) fn described_datasets(
    listing: &Listing<'_>,
    model_hash: &Sha256Hash,
) -> Result<Vec<DescribedDataset>, InternalError> {
    listing
        .datasets
        .iter()
        .map(|listed| described_dataset(listed, listing, model_hash))
        .collect()
}

fn described_dataset(
    listed: &ListedDataset<'_>,
    listing: &Listing<'_>,
    model_hash: &Sha256Hash,
) -> Result<DescribedDataset, InternalError> {
    let dataset = listed.dataset;
    let fields = listed
        .fields
        .iter()
        .map(|(field, logical_type)| described_field(dataset, field, logical_type, model_hash))
        .collect::<Result<_, _>>()?;
    let mut described = DescribedDataset::new(dataset.name.as_str(), fields);
    described.label.clone_from(&dataset.descriptions.label);
    described
        .description
        .clone_from(&dataset.descriptions.description);
    described.ai_context = ai_context(&dataset.descriptions, &dataset.location, model_hash);
    described.sql_metrics = Some(sql_metrics(dataset, listing));
    described.id = id(&dataset.descriptions);
    described.business = dataset_business(&dataset.descriptions)?;
    Ok(described)
}

/// The references of the listed metrics exposed on the relation of `dataset`, in the order of
/// the description's `metrics` (DSC-3.1, DSC-3.4, QRY-5.2).
fn sql_metrics(dataset: &Dataset, listing: &Listing<'_>) -> Vec<String> {
    let mut references: Vec<String> = listing
        .metrics
        .iter()
        .filter(|listed| listed.exposed_on.as_ref() == Some(&dataset.name))
        .map(|listed| listed.reference.clone())
        .collect();
    references.sort_by(|left, right| compare_names(left, right));
    references
}

fn described_field(
    dataset: &Dataset,
    field: &Field,
    logical_type: &LogicalType,
    model_hash: &Sha256Hash,
) -> Result<DescribedField, InternalError> {
    let mut described = DescribedField::new(
        format!("{}.{}", dataset.name.as_str(), field.name.as_str()),
        logical_type.clone(),
        field.is_time.unwrap_or(false),
        time_grains(logical_type),
    );
    described.label.clone_from(&field.descriptions.label);
    described
        .description
        .clone_from(&field.descriptions.description);
    described.ai_context = ai_context(&field.descriptions, &field.location, model_hash);
    described.id = id(&field.descriptions);
    described.business = business(&field.descriptions)?;
    Ok(described)
}

/// Every grain for a date or timestamp, none for any other type (DSC-3.8).
fn time_grains(logical_type: &LogicalType) -> Vec<Grain> {
    match logical_type {
        LogicalType::Date | LogicalType::Timestamp { .. } => TIME_GRAINS.to_vec(),
        _ => Vec::new(),
    }
}
