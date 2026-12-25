//! The errors of E2 (E2-6), each with its specification code and its location in the query.

use std::fmt;

use menura_contracts::types::compiled_plan::{
    Alternatives, Diagnostic, DiagnosticLocation, InputDocument,
};
use menura_expressions::typing::TypingCode;
use menura_model::internal_model::DiagnosticCode;
use menura_representations::origin::QueryLocation;

/// The codes rows 3 to 12b of E2-5 report.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BindCode {
    /// `E_NAME_NOT_FOUND`: an unknown or unauthorized name (row 3).
    NameNotFound,
    /// `E_METRIC_IN_DIMENSIONS`: a metric used as a dimension (row 4).
    MetricInDimensions,
    /// `E_FIELD_IN_METRICS`: a field used as a metric (row 5).
    FieldInMetrics,
    /// `E_AGGREGATE_IN_WHERE`: an aggregate or a metric in a filter (row 6).
    AggregateInWhere,
    /// `E_WINDOW_IN_WHERE`: a windowed call in a filter (row 7, E1-3.2).
    WindowInWhere,
    /// `E_CROSS_DATASET_FILTER`: a filter that reads fields of more than one dataset (row 8).
    CrossDatasetFilter,
    /// `E_NAME_COLLISION`: a repeated output name (row 9).
    NameCollision,
    /// `E_UNAGGREGATED_FINER_GRAIN_REFERENCE`: a metric made unusable by that rule (row 10).
    UnaggregatedFinerGrainReference,
    /// `E_DEFERRED_WINDOWED_METRIC`: a metric made unusable by a window function (row 11).
    DeferredWindowedMetric,
    /// `E_AMBIGUOUS_MEASURE_GRAIN`: a metric made unusable by that rule (row 12).
    AmbiguousMeasureGrain,
    /// The query error code of an element marked unusable in E0, such as `E0D-03` (row 12a,
    /// E0-4).
    Unusable(DiagnosticCode),
    /// The E0.f code of a typing problem in a filter, `E0F-03` to `E0F-09`; `E0F-06` for a
    /// filter that is not boolean (row 12b, E2-3.6).
    FilterType(TypingCode),
    /// The E0.f code of a typing problem in a SQL `SELECT` item over `AGG(…)` terms,
    /// `E0F-03` to `E0F-09` (row 12b, E1-4.2).
    ItemType(TypingCode),
    /// `E2-01`: a time grain or a date range on a field that is not a time field (E2-3.4).
    NotTimeField,
    /// `EQRY-09`: a time grain on a field that is not a dimension, or a second grain for one
    /// dimension (QRY-4.1).
    TimeGrainNotDimension,
    /// `EQRY-10`: an `order_by` output, or a `partition_by` item or `order_by` output of a
    /// `rankings` entry, that names no output (QRY-4.5, RNK-3.1); a name of a grouping set that
    /// names no dimension output (SQG-9.2).
    UnknownOrderOutput,
    /// `EQRY-11`: a date range whose `from` is after its `to` (QRY-4.2).
    ReversedDateRange,
    /// `EQRY-12`: a path whose relationships do not chain, or a second path for one pair
    /// (QRY-4.3).
    InvalidPath,
    /// `EQRY-03`: the query needs `reference_time` and has none: a relative date range, or a
    /// filter that reads the current date or time (QRY-2).
    MissingReferenceTime,
    /// `E_INVALID_QUERY`: a relative date range whose whole units leave the years 0001–9999
    /// (QRY-4.2).
    InvalidQuery,
    /// `EQRY-04`: a `limit` without an `order_by` over every dimension (QRY-4.6).
    LimitWithoutTotalOrder,
    /// `EQRY-14`: a `rankings` entry that partitions by a metric or rank output, or orders by
    /// a rank output (RNK-3.2, RNK-3.3).
    InvalidRankReference,
    /// `EQRY-15`: in a query with a join, `AGG(…)` of a semi-additive metric that SQJ-3.6 does
    /// not admit, or of a metric that reads one (SQJ-3.4).
    JoinedMetricWithoutPlan,
    /// `EQRY-16`: a measure column where a measure cannot be carried (SQN-3.4).
    MeasureNotCarried,
    /// `EQRY-17`: operands of a set operator with different column counts or incompatible
    /// column types (SQN-5.2).
    SetOperandMismatch,
    /// `EQRY-05`: a top-level query without aggregation, specified with the ordinary
    /// aggregates (SQN-1.3, E1-4.6 until then).
    OutsideSubset,
    /// `EQRY-05`: a `USING` name that two relations of one input of its join have as a field
    /// (row 3, SQJ-2.9, SQJ-2.15).
    AmbiguousUsingName,
    /// `EQRY-05`: wide-table form, a name a grouping set lists twice, more than 64 grouping
    /// sets, more than 31 dimension outputs, or `rankings` with `grouping_sets` (SQG-9.4).
    InvalidGroupingSets,
}

impl BindCode {
    /// The code as the specification writes it.
    ///
    /// ```
    /// use menura_e2_bind::BindCode;
    /// assert_eq!(BindCode::NameNotFound.as_str(), "E_NAME_NOT_FOUND");
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::NameNotFound => "E_NAME_NOT_FOUND",
            Self::MetricInDimensions => "E_METRIC_IN_DIMENSIONS",
            Self::FieldInMetrics => "E_FIELD_IN_METRICS",
            Self::AggregateInWhere => "E_AGGREGATE_IN_WHERE",
            Self::WindowInWhere => "E_WINDOW_IN_WHERE",
            Self::CrossDatasetFilter => "E_CROSS_DATASET_FILTER",
            Self::NameCollision => "E_NAME_COLLISION",
            Self::UnaggregatedFinerGrainReference => "E_UNAGGREGATED_FINER_GRAIN_REFERENCE",
            Self::DeferredWindowedMetric => "E_DEFERRED_WINDOWED_METRIC",
            Self::AmbiguousMeasureGrain => "E_AMBIGUOUS_MEASURE_GRAIN",
            Self::Unusable(code) => code.as_str(),
            Self::FilterType(code) | Self::ItemType(code) => code.as_str(),
            Self::NotTimeField => "E2-01",
            Self::TimeGrainNotDimension => "EQRY-09",
            Self::UnknownOrderOutput => "EQRY-10",
            Self::ReversedDateRange => "EQRY-11",
            Self::InvalidPath => "EQRY-12",
            Self::MissingReferenceTime => "EQRY-03",
            Self::InvalidQuery => "E_INVALID_QUERY",
            Self::LimitWithoutTotalOrder => "EQRY-04",
            Self::InvalidRankReference => "EQRY-14",
            Self::JoinedMetricWithoutPlan => "EQRY-15",
            Self::MeasureNotCarried => "EQRY-16",
            Self::SetOperandMismatch => "EQRY-17",
            Self::OutsideSubset | Self::AmbiguousUsingName | Self::InvalidGroupingSets => "EQRY-05",
        }
    }
}

impl fmt::Display for BindCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A diagnostic of E2: its code, its English message and the element of the query it is
/// located at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindDiagnostic {
    /// The code.
    pub code: BindCode,
    /// The message: it names the item as written and the fix, and never reveals what the user
    /// may not see (PLN-5.2).
    pub message: String,
    /// The element of the query document it is located at.
    pub location: QueryLocation,
    /// For `E_NAME_NOT_FOUND`, the names the user may write instead, in order (PLN-5.4);
    /// empty for every other code and when there are none.
    pub alternatives: Vec<String>,
}

impl BindDiagnostic {
    /// The diagnostic `code` at `location`, with `message`.
    pub(crate) fn new(code: BindCode, message: String, location: &QueryLocation) -> Self {
        Self {
            code,
            message,
            location: location.clone(),
            alternatives: Vec::new(),
        }
    }

    /// The same diagnostic carrying `alternatives` (PLN-5.4).
    pub(crate) fn with_alternatives(self, alternatives: Vec<String>) -> Self {
        Self {
            alternatives,
            ..self
        }
    }

    /// The diagnostic as the compile error document writes it (PLN-5), in the query document.
    #[must_use]
    pub fn to_diagnostic(&self) -> Diagnostic {
        let position = self.location.position();
        let mut diagnostic = Diagnostic::new(
            self.code.as_str(),
            self.message.clone(),
            Some(DiagnosticLocation::with_position(
                InputDocument::Query,
                self.location.pointer(),
                position.and_then(|position| u64::try_from(position.line()).ok()),
                position.and_then(|position| u64::try_from(position.column()).ok()),
            )),
        );
        diagnostic.alternatives = (!self.alternatives.is_empty())
            .then(|| Box::new(Alternatives::new(self.alternatives.clone())));
        diagnostic
    }
}

/// Why E2 stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindError {
    /// The first error of the query, in the order of E2-5 (E2-5.2).
    Diagnostic(BindDiagnostic),
    /// The query tree breaks the contract of E1 at an element. This is a defect of the stage
    /// that built the tree, not a query error, so it has no specification code.
    Invariant {
        /// What the tree breaks.
        violation: InvariantViolation,
        /// The element.
        location: QueryLocation,
    },
}

/// How a query tree breaks the contract of E1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvariantViolation {
    /// An element of the SQL form, an expression dimension or an inline metric, in a tree of
    /// the wide-table form, which has no `FROM` relation to read it through (E1-5).
    SqlFormElement,
    /// A path without relationships (QRY-4.3).
    PathWithoutRelationship,
    /// A date range whose bounds cannot be resolved to dates: a bound that is not a date,
    /// or a target that rows 3 to 12b left without a time field or a reference time.
    UnresolvableDateRange,
    /// An element that rows 3 to 5 left without the model elements its column or expression
    /// needs, such as a dimension that resolved to no field. This is a defect of E2 itself.
    UnboundElement,
}

impl fmt::Display for BindDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} at {}: {}",
            self.code,
            self.location.pointer(),
            self.message
        )
    }
}

impl std::error::Error for BindDiagnostic {}

impl fmt::Display for BindError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Diagnostic(diagnostic) => diagnostic.fmt(formatter),
            Self::Invariant {
                violation,
                location,
            } => write!(
                formatter,
                "internal error at {}: {violation}",
                location.pointer()
            ),
        }
    }
}

impl std::error::Error for BindError {}

impl fmt::Display for InvariantViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::SqlFormElement => "an element of the SQL form in a tree of the wide-table form",
            Self::PathWithoutRelationship => "a path without relationships",
            Self::UnresolvableDateRange => "a date range whose bounds cannot be resolved to dates",
            Self::UnboundElement => "an element left without the model elements it needs",
        })
    }
}

impl std::error::Error for InvariantViolation {}

impl BindError {
    /// The invariant error `violation` at `location`.
    pub(crate) fn invariant(violation: InvariantViolation, location: &QueryLocation) -> Self {
        Self::Invariant {
            violation,
            location: location.clone(),
        }
    }
}

impl From<BindDiagnostic> for BindError {
    fn from(diagnostic: BindDiagnostic) -> Self {
        Self::Diagnostic(diagnostic)
    }
}

#[cfg(test)]
mod tests {
    use menura_representations::origin::QueryLocation;

    use super::{BindCode, BindDiagnostic, BindError, InvariantViolation};

    #[test]
    fn a_bind_error_displays_its_code_location_and_message() {
        let location = QueryLocation::new("/query/dimensions/0", None);
        let error = BindError::from(BindDiagnostic::new(
            BindCode::OutsideSubset,
            "the dimension is outside the subset".to_owned(),
            &location,
        ));
        assert_eq!(
            error.to_string(),
            "EQRY-05 at /query/dimensions/0: the dimension is outside the subset"
        );
    }

    #[test]
    fn every_bind_invariant_violation_displays_what_the_tree_breaks() {
        let cases = [
            (
                InvariantViolation::SqlFormElement,
                "an element of the SQL form in a tree of the wide-table form",
            ),
            (
                InvariantViolation::PathWithoutRelationship,
                "a path without relationships",
            ),
            (
                InvariantViolation::UnresolvableDateRange,
                "a date range whose bounds cannot be resolved to dates",
            ),
            (
                InvariantViolation::UnboundElement,
                "an element left without the model elements it needs",
            ),
        ];
        for (violation, expected) in cases {
            let violation: &dyn std::error::Error = &violation;
            assert_eq!(violation.to_string(), expected);
        }
    }

    #[test]
    fn an_invariant_bind_error_is_a_std_error() {
        let location = QueryLocation::new("/query/path/0", None);
        let error = BindError::invariant(InvariantViolation::PathWithoutRelationship, &location);
        let error: &dyn std::error::Error = &error;
        assert_eq!(
            error.to_string(),
            "internal error at /query/path/0: a path without relationships"
        );
    }

    #[test]
    fn sqn_3_4_the_codes_of_nested_queries_print_as_their_specification_codes() {
        assert_eq!(BindCode::MeasureNotCarried.to_string(), "EQRY-16");
        assert_eq!(BindCode::SetOperandMismatch.to_string(), "EQRY-17");
        assert_eq!(BindCode::OutsideSubset.to_string(), "EQRY-05");
    }
}
