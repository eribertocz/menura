//! Constructors of the parts of the capability profile (DSC-4).

use crate::contract::ContractVersion;
use crate::types::audit_record::OssieFormat;
use crate::types::capabilities::{
    CapabilityLimits, OssieSupport, SupportedContract, SupportedExtension,
};

impl SupportedContract {
    /// Builds a `SupportedContract` from its members `contract` and `version`.
    #[must_use]
    pub fn new(contract: impl Into<String>, version: ContractVersion) -> Self {
        Self {
            contract: contract.into(),
            version,
        }
    }
}

impl SupportedExtension {
    /// Builds a `SupportedExtension` from its members `key` and `versions`.
    #[must_use]
    pub fn new(key: impl Into<String>, versions: Vec<u64>) -> Self {
        Self {
            key: key.into(),
            versions,
        }
    }
}

impl OssieSupport {
    /// Builds an `OssieSupport` from its members `normative`, `tracked_commit` and `formats`.
    #[must_use]
    pub fn new(
        normative: impl Into<String>,
        tracked_commit: impl Into<String>,
        formats: Vec<OssieFormat>,
    ) -> Self {
        Self {
            normative: normative.into(),
            tracked_commit: tracked_commit.into(),
            formats,
        }
    }
}

impl CapabilityLimits {
    /// Builds a `CapabilityLimits` from its members `max_identifier_length` and
    /// `max_decimal_precision`.
    #[must_use]
    pub fn new(max_identifier_length: u64, max_decimal_precision: u64) -> Self {
        Self {
            max_identifier_length,
            max_decimal_precision,
        }
    }
}
