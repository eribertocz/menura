//! Constructors of the parts of `menura.audit_record`.

use crate::hash::Sha256Hash;
use crate::types::audit_record::{
    Access, AuditInputs, AuthorizationDecision, CompileOptions, ErrorOutcome, LoadOptions,
    OssieFormat, PlanOutcome,
};
use crate::types::common::Dialect;

impl AuthorizationDecision {
    /// Builds an `AuthorizationDecision` from its members `object`, `decision` and `rule`.
    #[must_use]
    pub fn new(object: impl Into<String>, decision: Access, rule: impl Into<String>) -> Self {
        Self {
            object: object.into(),
            decision,
            rule: rule.into(),
        }
    }
}

impl AuditInputs {
    /// Builds an `AuditInputs` from its members `model`, `catalog_schema`, `catalog_state`, `query`
    /// and `security_fingerprint`.
    #[must_use]
    pub fn new(
        model: Sha256Hash,
        catalog_schema: Sha256Hash,
        catalog_state: Option<Sha256Hash>,
        query: Sha256Hash,
        security_fingerprint: Option<Sha256Hash>,
    ) -> Self {
        Self {
            model,
            catalog_schema,
            catalog_state,
            query,
            security_fingerprint,
        }
    }
}

impl PlanOutcome {
    /// Builds a `PlanOutcome` from its member `plan_hash`.
    #[must_use]
    pub fn new(plan_hash: Sha256Hash) -> Self {
        Self { plan_hash }
    }
}

impl ErrorOutcome {
    /// Builds an `ErrorOutcome` from its member `error_codes`.
    #[must_use]
    pub fn new(error_codes: Vec<String>) -> Self {
        Self { error_codes }
    }
}

impl LoadOptions {
    /// Builds a `LoadOptions` from its members `grant_authenticated_to_all`, `ossie_format` and
    /// `namespace`. Its optional members are absent.
    #[must_use]
    pub fn new(
        grant_authenticated_to_all: bool,
        ossie_format: OssieFormat,
        namespace: impl Into<String>,
    ) -> Self {
        Self {
            grant_authenticated_to_all,
            ossie_format,
            namespace: namespace.into(),
            model_name: None,
            data_source: None,
        }
    }
}

impl CompileOptions {
    /// Builds a `CompileOptions` from its member `dialect`.
    #[must_use]
    pub fn new(dialect: Dialect) -> Self {
        Self { dialect }
    }
}
