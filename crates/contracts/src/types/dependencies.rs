//! The model dependencies (DEP-2) and model diff (DEP-4) documents.

use serde::{Deserialize, Serialize};

use super::common::Producer;
use super::compiled_plan::PhysicalInput;
use super::descriptions::MetricKind;
use crate::contract::ContractVersion;
use crate::hash::Sha256Hash;

/// The `contract` value `menura.model_dependencies`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ModelDependenciesContract {
    /// The name the compiler writes.
    #[serde(rename = "menura.model_dependencies")]
    ModelDependencies,
}

/// The model-level dependency graph (DEP-1, DEP-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ModelDependenciesDocument {
    /// `menura.model_dependencies`.
    pub contract: ModelDependenciesContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// The compiler build (PLN-1).
    pub producer: Producer,
    /// The model hash (E0H-3.2).
    pub model_hash: Sha256Hash,
    /// One entry per dataset, summaries included, ordered by `object` (DEP-3.2).
    pub datasets: Vec<ElementDependencies>,
    /// One entry per relationship, ordered by `object`.
    pub relationships: Vec<ElementDependencies>,
    /// One entry per field, ordered by `object`.
    pub fields: Vec<ElementDependencies>,
    /// One entry per model or dataset metric, ordered by `object`.
    pub metrics: Vec<MetricDependencies>,
    /// One entry per row policy, ordered by `object`.
    pub policies: Vec<ElementDependencies>,
}

/// The members of [`ModelDependenciesDocument`], to build one outside this crate. The document is
/// `#[non_exhaustive]` so that a minor version can add a member (CON-6.6).
#[derive(Debug, Clone)]
pub struct ModelDependenciesMembers {
    /// `menura.model_dependencies`.
    pub contract: ModelDependenciesContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// The compiler build (PLN-1).
    pub producer: Producer,
    /// The model hash (E0H-3.2).
    pub model_hash: Sha256Hash,
    /// One entry per dataset, summaries included, ordered by `object` (DEP-3.2).
    pub datasets: Vec<ElementDependencies>,
    /// One entry per relationship, ordered by `object`.
    pub relationships: Vec<ElementDependencies>,
    /// One entry per field, ordered by `object`.
    pub fields: Vec<ElementDependencies>,
    /// One entry per model or dataset metric, ordered by `object`.
    pub metrics: Vec<MetricDependencies>,
    /// One entry per row policy, ordered by `object`.
    pub policies: Vec<ElementDependencies>,
}

impl From<ModelDependenciesMembers> for ModelDependenciesDocument {
    fn from(members: ModelDependenciesMembers) -> Self {
        let ModelDependenciesMembers {
            contract,
            contract_version,
            producer,
            model_hash,
            datasets,
            relationships,
            fields,
            metrics,
            policies,
        } = members;
        Self {
            contract,
            contract_version,
            producer,
            model_hash,
            datasets,
            relationships,
            fields,
            metrics,
            policies,
        }
    }
}

/// The dependencies of a dataset, relationship, field or row policy (DEP-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ElementDependencies {
    /// `<kind>:<name>`, with normalized names.
    pub object: String,
    /// The element's definition hash (DEP-3.10).
    pub definition_hash: Sha256Hash,
    /// The element's stable id, written as declared (SID-4.1); absent when the element declares
    /// none and in documents of contract versions 1.0.0 and 1.1.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// `false` for an element E0 marked unusable (E0-4.1).
    pub usable: bool,
    /// The code a query that reads the element gets; present only when `usable` is `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_error_code: Option<String>,
    /// Model elements it depends on, ordered as in PLN-4.4 with `dataset` first.
    pub model_inputs: Vec<String>,
    /// Catalog columns it depends on, ordered as in PLN-4.5.
    pub physical_inputs: Vec<PhysicalInput>,
    /// Row policies that restrict the rows it reads, ordered as in PLN-4.7.
    pub security_policies: Vec<String>,
    /// Datasets only: the catalog relations a query on the dataset may read, ordered comparing
    /// code points, without duplicates (DEP-3.5); absent before contract version 1.1.0 and on
    /// every other kind of element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<String>>,
}

/// The dependencies of a metric: those of every element, with its kind (DEP-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct MetricDependencies {
    /// `metric:<name>` or `metric:<dataset>.<metric>`, with normalized names.
    pub object: String,
    /// `base`, `derived` or `context` (DSC-2).
    pub kind: MetricKind,
    /// The metric's definition hash (DEP-3.10).
    pub definition_hash: Sha256Hash,
    /// The metric's stable id, written as declared (SID-4.1); absent when the metric declares
    /// none and in documents of contract versions 1.0.0 and 1.1.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// `false` for a metric E0 marked unusable (E0-4.1).
    pub usable: bool,
    /// The code a query that reads the metric gets; present only when `usable` is `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_error_code: Option<String>,
    /// Model elements it depends on, ordered as in PLN-4.4 with `dataset` first.
    pub model_inputs: Vec<String>,
    /// Catalog columns it depends on, ordered as in PLN-4.5.
    pub physical_inputs: Vec<PhysicalInput>,
    /// Row policies that restrict the rows it reads, ordered as in PLN-4.7.
    pub security_policies: Vec<String>,
}

/// The `contract` value `menura.model_diff`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ModelDiffContract {
    /// The name the compiler writes.
    #[serde(rename = "menura.model_diff")]
    ModelDiff,
}

/// The comparison of two model-dependency documents (DEP-4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ModelDiffDocument {
    /// `menura.model_diff`.
    pub contract: ModelDiffContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// The compiler build.
    pub producer: Producer,
    /// The `model_hash` of the old document.
    pub old_model_hash: Sha256Hash,
    /// The `model_hash` of the new document.
    pub new_model_hash: Sha256Hash,
    /// The changed elements, ordered by kind, then by `object` (DEP-4.3).
    pub changes: Vec<ModelChange>,
}

/// The members of [`ModelDiffDocument`], to build one outside this crate. The document is
/// `#[non_exhaustive]` so that a minor version can add a member (CON-6.6).
#[derive(Debug, Clone)]
pub struct ModelDiffMembers {
    /// `menura.model_diff`.
    pub contract: ModelDiffContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// The compiler build.
    pub producer: Producer,
    /// The `model_hash` of the old document.
    pub old_model_hash: Sha256Hash,
    /// The `model_hash` of the new document.
    pub new_model_hash: Sha256Hash,
    /// The changed elements, ordered by kind, then by `object` (DEP-4.3).
    pub changes: Vec<ModelChange>,
}

impl From<ModelDiffMembers> for ModelDiffDocument {
    fn from(members: ModelDiffMembers) -> Self {
        let ModelDiffMembers {
            contract,
            contract_version,
            producer,
            old_model_hash,
            new_model_hash,
            changes,
        } = members;
        Self {
            contract,
            contract_version,
            producer,
            old_model_hash,
            new_model_hash,
            changes,
        }
    }
}

/// One changed element (DEP-4.2), or one of the two entries of a rename (SID-5.3).
///
/// The rename members of the schema are one optional [`Rename`]: `renamed_to` on a `removed`
/// entry, `renamed_from` on an `added` entry, each with `definition_changed`. Decoding rejects
/// every other combination, and encoding a `changed` entry that carries a rename fails, so no
/// document this type reads or writes is in a shape the schema forbids.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "ModelChangeMembers")]
#[non_exhaustive]
pub struct ModelChange {
    /// The element, as `object` names it in the dependency documents.
    pub object: String,
    /// What happened to it.
    pub change: ChangeKind,
    /// The other entry of the rename this entry belongs to (SID-5.3); `None` for an element
    /// that is only added, removed or changed. Allowed only on `added` and `removed` entries.
    pub rename: Option<Rename>,
}

/// The link between the two entries of a rename (SID-5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rename {
    /// The `object` of the other entry: the new object on the `removed` entry (`renamed_to`),
    /// the old object on the `added` entry (`renamed_from`).
    pub counterpart: String,
    /// Whether the definition hashes of the two versions differ.
    pub definition_changed: bool,
}

/// The members of a change as the schema writes them.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelChangeMembers {
    object: String,
    change: ChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    renamed_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    renamed_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    definition_changed: Option<bool>,
}

impl TryFrom<ModelChangeMembers> for ModelChange {
    type Error = &'static str;

    fn try_from(members: ModelChangeMembers) -> Result<Self, Self::Error> {
        let counterpart = match (members.change, members.renamed_to, members.renamed_from) {
            (_, None, None) => None,
            (ChangeKind::Removed, Some(object), None) | (ChangeKind::Added, None, Some(object)) => {
                Some(object)
            }
            _ => return Err(RENAME_SHAPE),
        };
        let rename = match (counterpart, members.definition_changed) {
            (None, None) => None,
            (Some(counterpart), Some(definition_changed)) => Some(Rename {
                counterpart,
                definition_changed,
            }),
            _ => return Err(RENAME_SHAPE),
        };
        Ok(Self {
            object: members.object,
            change: members.change,
            rename,
        })
    }
}

impl TryFrom<&ModelChange> for ModelChangeMembers {
    type Error = &'static str;

    fn try_from(change: &ModelChange) -> Result<Self, Self::Error> {
        let (renamed_to, renamed_from, definition_changed) = match (change.change, &change.rename) {
            (_, None) => (None, None, None),
            (ChangeKind::Removed, Some(rename)) => (
                Some(rename.counterpart.clone()),
                None,
                Some(rename.definition_changed),
            ),
            (ChangeKind::Added, Some(rename)) => (
                None,
                Some(rename.counterpart.clone()),
                Some(rename.definition_changed),
            ),
            (ChangeKind::Changed, Some(_)) => return Err(RENAME_SHAPE),
        };
        Ok(Self {
            object: change.object.clone(),
            change: change.change,
            renamed_to,
            renamed_from,
            definition_changed,
        })
    }
}

impl Serialize for ModelChange {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ModelChangeMembers::try_from(self)
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }
}

/// Why a change cannot hold its rename members (SID-5.3).
const RENAME_SHAPE: &str = "SID-5.3: `renamed_to` belongs to a removed entry and `renamed_from` \
    to an added entry, each with `definition_changed`, and no entry has both";

/// What happened to an element between two models (DEP-4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ChangeKind {
    /// Only in the new model.
    Added,
    /// Only in the old model.
    Removed,
    /// In both, with a different definition hash.
    Changed,
}
