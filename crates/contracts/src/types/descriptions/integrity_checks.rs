//! The integrity checks document (CHK-2).

use serde::{Deserialize, Serialize};

use crate::contract::ContractVersion;
use crate::hash::Sha256Hash;
use crate::types::common::{Dialect, Grain, LogicalType, Parameter};

/// The `contract` value `menura.integrity_checks`, or its former name (CON-0.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum IntegrityChecksContract {
    /// The name the compiler writes (CON-0.5).
    #[serde(rename = "menura.integrity_checks")]
    IntegrityChecks,
    /// The former name, read until 1.0.0 and never written (CON-0.5).
    #[serde(rename = "semantic_compiler.integrity_checks")]
    FormerIntegrityChecks,
}

/// The integrity checks generated for a model (CHK-2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct IntegrityChecksDocument {
    /// `menura.integrity_checks`, or its former name.
    pub contract: IntegrityChecksContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// Model the checks were generated from.
    pub model_hash: Sha256Hash,
    /// Dialect of the check queries.
    pub dialect: Dialect,
    /// The checks.
    pub checks: Vec<IntegrityCheck>,
}

/// The members of [`IntegrityChecksDocument`], to build one outside this crate. The document is
/// `#[non_exhaustive]` so that a minor version can add a member (CON-6.6).
#[derive(Debug, Clone)]
pub struct IntegrityChecksMembers {
    /// `menura.integrity_checks`, or its former name.
    pub contract: IntegrityChecksContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// Model the checks were generated from.
    pub model_hash: Sha256Hash,
    /// Dialect of the check queries.
    pub dialect: Dialect,
    /// The checks.
    pub checks: Vec<IntegrityCheck>,
}

impl From<IntegrityChecksMembers> for IntegrityChecksDocument {
    fn from(members: IntegrityChecksMembers) -> Self {
        let IntegrityChecksMembers {
            contract,
            contract_version,
            model_hash,
            dialect,
            checks,
        } = members;
        Self {
            contract,
            contract_version,
            model_hash,
            dialect,
            checks,
        }
    }
}

/// Kind of integrity check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CheckKind {
    /// Relationship key uniqueness.
    KeyUniqueness,
    /// Foreign keys without a match.
    OrphanKeys,
    /// `from` rows of a temporal relationship with no version covering their time (VAL-2.16a).
    TemporalOrphans,
    /// Summary consistency.
    Summary,
    /// Population extension.
    Population,
    /// Semi-additive metric extension.
    SemiAdditive,
}

/// One integrity check (CHK-2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct IntegrityCheck {
    /// `<kind>:<target>`.
    pub check_id: String,
    /// Kind.
    pub kind: CheckKind,
    /// Relationship, dataset, summary or metric name.
    pub target: String,
    /// Definition hash (CHK-3).
    pub definition_hash: Sha256Hash,
    /// Read-only query; it passes when it returns zero rows.
    pub sql: String,
    /// Positional parameters of `sql`, in position order (CHK-7).
    pub parameters: Vec<CheckParameter>,
    /// Catalog relations it reads.
    pub sources: Vec<String>,
    /// The summary's build query: present on every `summary` check and on no other kind
    /// (CHK-5.4); absent before contract version 1.2.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<BuildQuery>,
    /// The grain of the summary's `coverage_field`: present on every `summary` check and on no
    /// other kind (CHK-5.6); absent before contract version 1.5.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_grain: Option<Grain>,
    /// The entry of `sources` that is the summary's base relation: present on every `summary`
    /// check and on no other kind (CHK-5.6); absent before contract version 1.5.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
}

/// The build query of a summary (CHK-5.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct BuildQuery {
    /// Read-only query in the dialect.
    pub sql: String,
    /// Positional parameters of `sql`, with the same bindings as the check (CHK-7).
    pub parameters: Vec<CheckParameter>,
    /// Result columns, in order.
    pub columns: Vec<String>,
}

/// A positional parameter of a check or build query (CHK-7.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum CheckParameter {
    /// A value the compiler fixed; the pipeline binds it unchanged.
    Fixed(Parameter),
    /// A slot the pipeline fills at run time.
    Bound(BoundParameter),
}

/// A parameter slot the pipeline fills at run time (CHK-7.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct BoundParameter {
    /// Position, from 1 (`$1`).
    pub position: u64,
    /// Logical type of the slot: always `text` (CHK-7.2).
    pub logical_type: TextLogicalType,
    /// What the pipeline binds.
    pub binding: Binding,
}

/// The logical type `{"kind": "text"}`, the only type of a parameter slot (CHK-7.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "LogicalType", into = "LogicalType")]
#[non_exhaustive]
pub struct TextLogicalType;

impl TextLogicalType {
    /// The logical type `{"kind": "text"}`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl TryFrom<LogicalType> for TextLogicalType {
    type Error = String;

    fn try_from(logical_type: LogicalType) -> Result<Self, Self::Error> {
        match logical_type {
            LogicalType::Text => Ok(Self),
            other => Err(format!("a parameter slot has type text, not {other:?}")),
        }
    }
}

impl From<TextLogicalType> for LogicalType {
    fn from(_: TextLogicalType) -> Self {
        LogicalType::Text
    }
}

/// What the pipeline binds to a parameter slot (CHK-7.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Binding {
    /// An IANA time-zone name (CHK-7.3).
    TimeZone,
    /// The first period of the range, in canonical form (CHK-7.4).
    PeriodFrom,
    /// The last period of the range, in canonical form (CHK-7.4).
    PeriodTo,
}
