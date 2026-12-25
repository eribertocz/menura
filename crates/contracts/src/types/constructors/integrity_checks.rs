//! Constructors of the parts of `menura.integrity_checks`.

use crate::hash::Sha256Hash;
use crate::types::descriptions::{
    Binding, BoundParameter, BuildQuery, CheckKind, CheckParameter, IntegrityCheck, TextLogicalType,
};

impl BoundParameter {
    /// Builds a `BoundParameter` from its members `position`, `logical_type` and `binding`.
    #[must_use]
    pub fn new(position: u64, logical_type: TextLogicalType, binding: Binding) -> Self {
        Self {
            position,
            logical_type,
            binding,
        }
    }
}

impl BuildQuery {
    /// Builds a `BuildQuery` from its members `sql`, `parameters` and `columns`.
    #[must_use]
    pub fn new(
        sql: impl Into<String>,
        parameters: Vec<CheckParameter>,
        columns: Vec<String>,
    ) -> Self {
        Self {
            sql: sql.into(),
            parameters,
            columns,
        }
    }
}

impl IntegrityCheck {
    /// Builds an `IntegrityCheck` from its members `check_id`, `kind`, `target`, `definition_hash`,
    /// `sql`, `parameters` and `sources`. Its optional members are absent.
    #[must_use]
    pub fn new(
        check_id: impl Into<String>,
        kind: CheckKind,
        target: impl Into<String>,
        definition_hash: Sha256Hash,
        sql: impl Into<String>,
        parameters: Vec<CheckParameter>,
        sources: Vec<String>,
    ) -> Self {
        Self {
            check_id: check_id.into(),
            kind,
            target: target.into(),
            definition_hash,
            sql: sql.into(),
            parameters,
            sources,
            build: None,
            coverage_grain: None,
            base: None,
        }
    }
}
