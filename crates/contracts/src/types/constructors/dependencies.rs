//! Constructors of the parts of `menura.model_dependencies` and `menura.model_diff`.

use crate::hash::Sha256Hash;
use crate::types::compiled_plan::PhysicalInput;
use crate::types::dependencies::Rename;
use crate::types::dependencies::{
    ChangeKind, ElementDependencies, MetricDependencies, ModelChange,
};
use crate::types::descriptions::MetricKind;

impl Rename {
    /// Builds the rename of a change from the other entry's object and whether the definition
    /// hashes of the two versions differ.
    ///
    /// ```
    /// use menura_contracts::types::dependencies::Rename;
    ///
    /// let rename = Rename::new("metric:B", true);
    /// assert!(rename.definition_changed);
    /// ```
    #[must_use]
    pub fn new(counterpart: impl Into<String>, definition_changed: bool) -> Self {
        Self {
            counterpart: counterpart.into(),
            definition_changed,
        }
    }
}

impl ElementDependencies {
    /// Builds an `ElementDependencies` from its members `object`, `definition_hash`, `usable`,
    /// `model_inputs`, `physical_inputs` and `security_policies`. Its optional members are absent.
    #[must_use]
    pub fn new(
        object: impl Into<String>,
        definition_hash: Sha256Hash,
        usable: bool,
        model_inputs: Vec<String>,
        physical_inputs: Vec<PhysicalInput>,
        security_policies: Vec<String>,
    ) -> Self {
        Self {
            object: object.into(),
            definition_hash,
            id: None,
            usable,
            query_error_code: None,
            model_inputs,
            physical_inputs,
            security_policies,
            sources: None,
        }
    }
}

impl MetricDependencies {
    /// Builds a `MetricDependencies` from its members `object`, `kind`, `definition_hash`,
    /// `usable`, `model_inputs`, `physical_inputs` and `security_policies`. Its optional members
    /// are absent.
    #[must_use]
    pub fn new(
        object: impl Into<String>,
        kind: MetricKind,
        definition_hash: Sha256Hash,
        usable: bool,
        model_inputs: Vec<String>,
        physical_inputs: Vec<PhysicalInput>,
        security_policies: Vec<String>,
    ) -> Self {
        Self {
            object: object.into(),
            kind,
            definition_hash,
            id: None,
            usable,
            query_error_code: None,
            model_inputs,
            physical_inputs,
            security_policies,
        }
    }
}

impl ModelChange {
    /// Builds a `ModelChange` from its members `object` and `change`. Its optional member is
    /// absent.
    #[must_use]
    pub fn new(object: impl Into<String>, change: ChangeKind) -> Self {
        Self {
            object: object.into(),
            change,
            rename: None,
        }
    }
}
