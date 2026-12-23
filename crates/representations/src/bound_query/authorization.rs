//! The authorization decisions of E2 (E2-4.7).

use menura_contracts::types::audit_record::Access;
use menura_model::internal_model::{AccessMode, FieldPath, NormalizedName, RoleName};

use super::elements::MetricPath;

/// An object the query uses, as authorized.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AuthorizedObject {
    /// A dataset (E2-4.1).
    Dataset(NormalizedName),
    /// A field (E2-4.2).
    Field(FieldPath),
    /// A metric (E2-4.3).
    Metric(MetricPath),
}

/// The model rule that took an authorization decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorizationRule {
    /// The dataset's `access` (SCY-3), with its mode.
    DatasetAccess(AccessMode),
    /// The dataset has no `access`, so it is inaccessible (SCY-3.0).
    NoDatasetAccess,
    /// A field restriction of the dataset (SCY-3.1), with the roles it admits.
    FieldRestriction(Vec<RoleName>),
    /// No field restriction names the field.
    NoFieldRestriction,
    /// The decisions on the datasets and fields the metric's components read (E2-4.3).
    MetricComponents,
}

/// One authorization decision, recorded for the audit record (E2-4.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizationDecision {
    /// The object decided on.
    pub object: AuthorizedObject,
    /// Granted or denied.
    pub access: Access,
    /// The rule that decided.
    pub rule: AuthorizationRule,
}
