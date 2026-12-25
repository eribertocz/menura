//! Constructors of the types shared by several contract documents.

use serde_json::Value;

use crate::contract::ContractVersion;
use crate::types::common::{Decision, Step, Token};
use crate::types::common::{LogicalType, Parameter, Producer};

impl Token {
    /// Builds a token from its source and the immutable state of that source.
    ///
    /// ```
    /// use menura_contracts::types::common::Token;
    ///
    /// let token = Token::new("warehouse", "8");
    /// assert_eq!(token.snapshot, "8");
    /// ```
    #[must_use]
    pub fn new(origin: impl Into<String>, snapshot: impl Into<String>) -> Self {
        Self {
            origin: origin.into(),
            snapshot: snapshot.into(),
        }
    }
}

impl Decision {
    /// Builds a decision of a stage from what was decided and why, without a rule ID or a subject.
    ///
    /// ```
    /// use menura_contracts::types::common::{Decision, Step};
    ///
    /// let mut decision = Decision::new(Step::E2, "role ignored", "the model does not declare it");
    /// decision.code = Some("SEC-3.2".to_owned());
    /// assert_eq!(decision.subject, None);
    /// ```
    #[must_use]
    pub fn new(step: Step, decision: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            code: None,
            step,
            subject: None,
            decision: decision.into(),
            reason: reason.into(),
        }
    }
}

impl Parameter {
    /// Builds a `Parameter` from its members `position`, `logical_type` and `value`.
    #[must_use]
    pub fn new(position: u64, logical_type: LogicalType, value: Value) -> Self {
        Self {
            position,
            logical_type,
            value,
        }
    }
}

impl Producer {
    /// Builds a `Producer` from its members `compiler_version`, `ossie_normative`,
    /// `ossie_tracked_commit` and `tzdata_version`.
    #[must_use]
    pub fn new(
        compiler_version: ContractVersion,
        ossie_normative: impl Into<String>,
        ossie_tracked_commit: impl Into<String>,
        tzdata_version: impl Into<String>,
    ) -> Self {
        Self {
            compiler_version,
            ossie_normative: ossie_normative.into(),
            ossie_tracked_commit: ossie_tracked_commit.into(),
            tzdata_version: tzdata_version.into(),
        }
    }
}
