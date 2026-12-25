//! Constructors of the parts of `menura.compiled_plan` and `menura.compile_error`.

use crate::hash::Sha256Hash;
use crate::types::common::{LogicalType, Token};
use crate::types::compiled_plan::{Alternatives, Diagnostic, DiagnosticLocation, InputDocument};
use crate::types::compiled_plan::{
    CacheKey, ColumnRole, DataVersion, FilterOperator, FilterTerm, Limits, Lineage, PhysicalInput,
    ResultColumn,
};

impl Diagnostic {
    /// Builds a diagnostic from its code, message and location, without alternatives.
    ///
    /// ```
    /// use menura_contracts::types::compiled_plan::Diagnostic;
    ///
    /// let diagnostic = Diagnostic::new("EQRY-02", "unknown metric `revenu`", None);
    /// assert_eq!(diagnostic.alternatives, None);
    /// ```
    #[must_use]
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        location: Option<DiagnosticLocation>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            location,
            alternatives: None,
        }
    }
}

impl DiagnosticLocation {
    /// Builds a location from its input document and JSON Pointer, without a line or a column.
    ///
    /// ```
    /// use menura_contracts::types::compiled_plan::{DiagnosticLocation, InputDocument};
    ///
    /// let location = DiagnosticLocation::new(InputDocument::Query, "/metrics/0");
    /// assert_eq!(location.line, None);
    /// ```
    #[must_use]
    pub fn new(document: InputDocument, pointer: impl Into<String>) -> Self {
        Self {
            document,
            pointer: pointer.into(),
            line: None,
            column: None,
        }
    }

    /// Builds a location from its input document, JSON Pointer, line and column.
    ///
    /// ```
    /// use menura_contracts::types::compiled_plan::{DiagnosticLocation, InputDocument};
    ///
    /// let location = DiagnosticLocation::with_position(InputDocument::Model, "/datasets", Some(3), Some(5));
    /// assert_eq!(location.column, Some(5));
    /// ```
    #[must_use]
    pub fn with_position(
        document: InputDocument,
        pointer: impl Into<String>,
        line: Option<u64>,
        column: Option<u64>,
    ) -> Self {
        Self {
            document,
            pointer: pointer.into(),
            line,
            column,
        }
    }
}

impl Alternatives {
    /// Builds the alternatives of a diagnostic from their names.
    ///
    /// ```
    /// use menura_contracts::types::compiled_plan::Alternatives;
    ///
    /// let alternatives = Alternatives::new(vec!["metric:revenue".to_owned()]);
    /// assert_eq!(alternatives.0.len(), 1);
    /// ```
    #[must_use]
    pub fn new(names: Vec<String>) -> Self {
        Self(names)
    }
}

impl ResultColumn {
    /// Builds a `ResultColumn` from its members `name`, `role`, `logical_type`, `physical_type` and
    /// `nullable`. Its optional member is absent.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        role: ColumnRole,
        logical_type: LogicalType,
        physical_type: impl Into<String>,
        nullable: bool,
    ) -> Self {
        Self {
            name: name.into(),
            role,
            logical_type,
            physical_type: physical_type.into(),
            nullable,
            expression: None,
        }
    }
}

impl FilterTerm {
    /// Builds a `FilterTerm` from its members `objects`, `operator`, `parameters` and `inlined`.
    #[must_use]
    pub fn new(
        objects: Vec<String>,
        operator: FilterOperator,
        parameters: Vec<u64>,
        inlined: bool,
    ) -> Self {
        Self {
            objects,
            operator,
            parameters,
            inlined,
        }
    }
}

impl PhysicalInput {
    /// Builds a `PhysicalInput` from its members `source` and `column`.
    #[must_use]
    pub fn new(source: impl Into<String>, column: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            column: column.into(),
        }
    }
}

impl DataVersion {
    /// Builds a `DataVersion` from its members `source`, `period` and `version`.
    #[must_use]
    pub fn new(source: impl Into<String>, period: impl Into<String>, version: Token) -> Self {
        Self {
            source: source.into(),
            period: period.into(),
            version,
        }
    }
}

impl CacheKey {
    /// Builds a `CacheKey` from its members `key`, `plan_hash`, `security_fingerprint` and
    /// `data_versions`.
    #[must_use]
    pub fn new(
        key: Sha256Hash,
        plan_hash: Sha256Hash,
        security_fingerprint: Sha256Hash,
        data_versions: Option<Vec<DataVersion>>,
    ) -> Self {
        Self {
            key,
            plan_hash,
            security_fingerprint,
            data_versions,
        }
    }
}

impl Lineage {
    /// Builds a `Lineage` from its members `output`, `model_inputs`, `physical_inputs`, `summary`
    /// and `security_policies`.
    #[must_use]
    pub fn new(
        output: impl Into<String>,
        model_inputs: Vec<String>,
        physical_inputs: Vec<PhysicalInput>,
        summary: Option<String>,
        security_policies: Vec<String>,
    ) -> Self {
        Self {
            output: output.into(),
            model_inputs,
            physical_inputs,
            summary,
            security_policies,
        }
    }
}

impl Limits {
    /// Builds a `Limits` from its members `timeout_ms` and `max_rows`.
    #[must_use]
    pub fn new(timeout_ms: u64, max_rows: Option<u64>) -> Self {
        Self {
            timeout_ms,
            max_rows,
        }
    }
}
