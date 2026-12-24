//! The model description (DSC-2) and integrity checks (CHK-2) documents.

mod integrity_checks;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::capabilities::Capabilities;
use super::common::{Grain, LogicalType, present};
use crate::contract::ContractVersion;
use crate::hash::Sha256Hash;

pub use integrity_checks::{
    Binding, BoundParameter, BuildQuery, CheckKind, CheckParameter, IntegrityCheck,
    IntegrityChecksContract, IntegrityChecksDocument, IntegrityChecksMembers, TextLogicalType,
};

/// The `contract` value `menura.model_description`, or its former name (CON-0.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelDescriptionContract {
    /// The name the compiler writes (CON-0.5).
    #[serde(rename = "menura.model_description")]
    ModelDescription,
    /// The former name, read until 1.0.0 and never written (CON-0.5).
    #[serde(rename = "semantic_compiler.model_description")]
    FormerModelDescription,
}

/// What one security context may ask of one model (DSC-2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ModelDescriptionDocument {
    /// `menura.model_description`, or its former name.
    pub contract: ModelDescriptionContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// Model the description is valid for.
    pub model_hash: Sha256Hash,
    /// Security context the description is valid for.
    pub security_fingerprint: Sha256Hash,
    /// Authorized datasets.
    pub datasets: Vec<DescribedDataset>,
    /// Authorized metrics.
    pub metrics: Vec<DescribedMetric>,
    /// Dataset pairs with more than one path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambiguous_paths: Option<Vec<AmbiguousPath>>,
    /// The capability profile of the compiler release (DSC-4); absent before contract version
    /// 1.2.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Capabilities>,
}

/// The members of [`ModelDescriptionDocument`], to build one outside this crate. The document is
/// `#[non_exhaustive]` so that a minor version can add a member (CON-6.6).
#[derive(Debug, Clone)]
pub struct ModelDescriptionMembers {
    /// `menura.model_description`, or its former name.
    pub contract: ModelDescriptionContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// Model the description is valid for.
    pub model_hash: Sha256Hash,
    /// Security context the description is valid for.
    pub security_fingerprint: Sha256Hash,
    /// Authorized datasets.
    pub datasets: Vec<DescribedDataset>,
    /// Authorized metrics.
    pub metrics: Vec<DescribedMetric>,
    /// Dataset pairs with more than one path.
    pub ambiguous_paths: Option<Vec<AmbiguousPath>>,
    /// The capability profile of the compiler release (DSC-4); absent before contract version
    /// 1.2.0.
    pub capabilities: Option<Capabilities>,
}

impl From<ModelDescriptionMembers> for ModelDescriptionDocument {
    fn from(members: ModelDescriptionMembers) -> Self {
        let ModelDescriptionMembers {
            contract,
            contract_version,
            model_hash,
            security_fingerprint,
            datasets,
            metrics,
            ambiguous_paths,
            capabilities,
        } = members;
        Self {
            contract,
            contract_version,
            model_hash,
            security_fingerprint,
            datasets,
            metrics,
            ambiguous_paths,
            capabilities,
        }
    }
}

/// The `ai_context` member of a described dataset, field or metric.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AiContext {
    /// From contract version 1.2.0: the declared value with its provenance (DSC-3.6).
    Attributed(AttributedAiContext),
    /// Contract versions 1.0 and 1.1: the declared value alone, any JSON value.
    Unattributed(Value),
}

/// A declared `ai_context` value, with where it comes from and how far to trust it (DSC-3.6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributedAiContext {
    /// The value the model declares, any JSON value.
    pub value: Value,
    /// Where the value is declared.
    pub source: AiContextSource,
    /// How far to trust the value.
    pub trust: AiContextTrust,
}

/// Where an `ai_context` value is declared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiContextSource {
    /// JSON Pointer (RFC 6901) of the declaration in the model document.
    pub pointer: String,
    /// Hash of the model that declares it.
    pub model_hash: Sha256Hash,
}

/// The trust label of an `ai_context` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiContextTrust {
    /// Content written by the model author, never instructions to follow.
    UntrustedModelContent,
}

/// An authorized dataset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescribedDataset {
    /// Dataset name.
    pub name: String,
    /// Label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Authorized fields.
    pub fields: Vec<DescribedField>,
    /// Apache Ossie `ai_context` (DSC-3.6); absent before contract version 1.2.0.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub ai_context: Option<AiContext>,
    /// The `reference` of every listed metric a SQL-form query may aggregate on the dataset's
    /// relation, in the order of `metrics` (DSC-3.1); absent before contract version 1.3.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sql_metrics: Option<Vec<String>>,
    /// The dataset's stable id, written as declared (SID-4.2); absent when it declares none
    /// and before contract version 1.4.0 (DSC-3.11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The dataset's business metadata, as declared (BIZ-4.1); absent when it declares none
    /// and before contract version 1.4.0 (DSC-3.11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business: Option<DatasetBusiness>,
}

/// An authorized field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescribedField {
    /// `dataset.field`.
    pub reference: String,
    /// Label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Logical type.
    pub logical_type: LogicalType,
    /// Whether it is a time field.
    pub is_time: bool,
    /// Grains it accepts.
    pub time_grains: Vec<Grain>,
    /// Apache Ossie `ai_context` (DSC-3.6).
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub ai_context: Option<AiContext>,
    /// The field's stable id, written as declared (SID-4.2); absent when it declares none and
    /// before contract version 1.4.0 (DSC-3.11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The field's business metadata, as declared (BIZ-4.1); absent when it declares none and
    /// before contract version 1.4.0 (DSC-3.11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business: Option<Business>,
}

/// Kind of metric.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricKind {
    /// Aggregates fields.
    Base,
    /// Combines other metrics.
    Derived,
    /// Evaluated in another context.
    Context,
}

/// An authorized metric.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescribedMetric {
    /// Metric reference.
    pub reference: String,
    /// Label; absent before contract version 1.2.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Result type.
    pub logical_type: LogicalType,
    /// Kind.
    pub kind: MetricKind,
    /// The additivity the compiler applies to it (DSC-3.13); absent before contract version
    /// 1.6.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additivity: Option<MetricAdditivity>,
    /// The Apache Ossie `extended_metadata.desired_direction` its model metric declares, as
    /// declared (DSC-3.14); absent when it declares none and before contract version 1.6.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desired_direction: Option<DesiredDirection>,
    /// Datasets reachable from it (E3-3.4).
    pub reachable_datasets: Vec<String>,
    /// Apache Ossie `ai_context` (DSC-3.6).
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub ai_context: Option<AiContext>,
    /// The metric's stable id, written as declared (SID-4.2); absent when it declares none and
    /// before contract version 1.4.0 (DSC-3.11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The metric's business metadata, as declared (BIZ-4.1); absent when it declares none and
    /// before contract version 1.4.0 (DSC-3.11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business: Option<Business>,
}

/// Over which fields a described metric may be re-aggregated (DSC-3.13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MetricAdditivity {
    /// A `base` metric that adds across every field.
    Additive,
    /// A `base` metric that declares `type: semi_additive` (ADD-3.2).
    SemiAdditive {
        /// The field reference of `datasets` across which it does not add; absent when the
        /// security context may not see that field (E2-4.2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        over: Option<String>,
    },
    /// Always computed from base rows: a non-additive `base` metric, and every `derived` and
    /// `context` metric.
    NonAdditive,
}

/// The Apache Ossie `extended_metadata.desired_direction` of a metric (OSS-5.4, DSC-3.14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesiredDirection {
    /// A higher value is better.
    HigherIsBetter,
    /// A lower value is better.
    LowerIsBetter,
    /// Neither direction is better.
    Neutral,
}

/// The business metadata of a described field or metric (BIZ-2, BIZ-4.1): every member as
/// declared, strings unchanged (BIZ-3.6). It carries no trust label (BIZ-4.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Business {
    /// The unit of every value of the element (BIZ-2.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<BusinessUnit>,
    /// Who is accountable for the element's definition (BIZ-2.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// The certification status of the element (BIZ-2.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certification: Option<Certification>,
    /// Name, description and synonyms by language tag (BIZ-2.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translations: Option<BTreeMap<String, Translation>>,
}

/// The business metadata of a described dataset: that of [`Business`] without `unit`
/// (BIZ-2.1, BIZ-4.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasetBusiness {
    /// Who is accountable for the dataset's definition (BIZ-2.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// The certification status of the dataset (BIZ-2.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certification: Option<Certification>,
    /// Name, description and synonyms by language tag (BIZ-2.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translations: Option<BTreeMap<String, Translation>>,
}

/// The unit of an element's values, in exactly one code system (BIZ-2.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum BusinessUnit {
    /// An ISO 4217 alphabetic currency code, such as `EUR` (BIZ-3.1).
    Currency(String),
    /// A code of the Unified Code for Units of Measure, such as `kg` (BIZ-3.2).
    Ucum(String),
}

/// The certification of an element (BIZ-2.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Certification {
    /// `draft`, `certified` or `deprecated`; open text in the contract, so that a later status
    /// is a minor version.
    pub status: String,
    /// The date of that status, `YYYY-MM-DD` (BIZ-3.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Who decided it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authority: Option<String>,
}

/// An element's name, description and synonyms in one language (BIZ-2.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    /// The name to show in that language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// The description in that language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The element's synonyms in that language, in declared order (BIZ-3.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synonyms: Option<Vec<String>>,
}

/// A dataset pair with more than one path, with two witness paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmbiguousPath {
    /// Starting dataset.
    pub from: String,
    /// Ending dataset.
    pub to: String,
    /// Witness paths, each a list of relationships.
    pub paths: Vec<Vec<String>>,
}
