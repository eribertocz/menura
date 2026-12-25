//! Constructors of the parts of `menura.model_description`.

use serde_json::Value;

use crate::hash::Sha256Hash;
use crate::types::common::{Grain, LogicalType};
use crate::types::descriptions::{
    AiContextSource, AiContextTrust, AmbiguousPath, AttributedAiContext, DescribedDataset,
    DescribedField, DescribedMetric, MetricKind,
};

impl DescribedMetric {
    /// Builds a `DescribedMetric` from its members `reference`, `logical_type`, `kind` and
    /// `reachable_datasets`. Its optional members are absent.
    #[must_use]
    pub fn new(
        reference: impl Into<String>,
        logical_type: LogicalType,
        kind: MetricKind,
        reachable_datasets: Vec<String>,
    ) -> Self {
        Self {
            reference: reference.into(),
            label: None,
            description: None,
            logical_type,
            kind,
            reachable_datasets,
            ai_context: None,
            id: None,
            business: None,
        }
    }
}

impl DescribedField {
    /// Builds a `DescribedField` from its members `reference`, `logical_type`, `is_time` and
    /// `time_grains`. Its optional members are absent.
    #[must_use]
    pub fn new(
        reference: impl Into<String>,
        logical_type: LogicalType,
        is_time: bool,
        time_grains: Vec<Grain>,
    ) -> Self {
        Self {
            reference: reference.into(),
            label: None,
            description: None,
            logical_type,
            is_time,
            time_grains,
            ai_context: None,
            id: None,
            business: None,
        }
    }
}

impl DescribedDataset {
    /// Builds a `DescribedDataset` from its members `name` and `fields`. Its optional members are
    /// absent.
    #[must_use]
    pub fn new(name: impl Into<String>, fields: Vec<DescribedField>) -> Self {
        Self {
            name: name.into(),
            label: None,
            description: None,
            fields,
            ai_context: None,
            sql_metrics: None,
            id: None,
            business: None,
        }
    }
}

impl AmbiguousPath {
    /// Builds an `AmbiguousPath` from its members `from`, `to` and `paths`.
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>, paths: Vec<Vec<String>>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            paths,
        }
    }
}

impl AttributedAiContext {
    /// Builds an `AttributedAiContext` from its members `value`, `source` and `trust`.
    #[must_use]
    pub fn new(value: Value, source: AiContextSource, trust: AiContextTrust) -> Self {
        Self {
            value,
            source,
            trust,
        }
    }
}

impl AiContextSource {
    /// Builds an `AiContextSource` from its members `pointer` and `model_hash`.
    #[must_use]
    pub fn new(pointer: impl Into<String>, model_hash: Sha256Hash) -> Self {
        Self {
            pointer: pointer.into(),
            model_hash,
        }
    }
}
