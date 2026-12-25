//! The errors of E4: `E_NAME_COLLISION`, `ESEC-02`, `EQRY-03`, `E4-02`, `E4-03`, `E4-04`, and
//! the internal errors of an input the stages before E4 never produce.

use std::fmt;

use menura_contracts::types::compiled_plan::{Diagnostic, DiagnosticLocation, InputDocument};
use menura_representations::logical_plan::{MalformedNode, PlanShapeError};
use menura_representations::origin::{Origin, QueryLocation};
use menura_security::RowFilterError;

/// The message of `EQRY-03` in E4: it names neither the policy nor its dataset (SCY-4a.1).
const MISSING_REFERENCE_TIME: &str =
    "the query needs `reference_time` to apply the security rules; add it to the query";

/// The message of `E4-02` (E4-8.6).
const MISSING_TIME_KEY: &str = "this metric is evaluated over a period of its time dimension; \
    group by that time dimension once, at a grain equal to or finer than the period's, with a \
    time grain for a timestamp, and not by week for a month or a quarter";

/// The message of `E4-04` (WIN-5.2, WIN-5.4).
const MISSING_WINDOW_KEY: &str = "this metric is a running total or a moving window over the \
    periods of its time dimension; group by that time dimension once, with a time grain for a \
    timestamp, and for a trailing window at the grain of its periods";

/// The message of `E4-03` (ADD-4.9).
const SPLIT_SNAPSHOT: &str = "this grain is finer than the `snapshot_grain` of a semi-additive \
    metric, whose snapshots cannot be split; group by its `snapshot_grain` or a coarser grain";

/// Why E4 stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// `E_NAME_COLLISION`: under the JSON result binding, two result names are equal, compared
    /// as E2-5.5 states (QRY-8.4, E4-9.3, E2-5 row 17a), located at the later of the two
    /// outputs.
    NameCollision {
        /// The name the two outputs share, as the later one writes it.
        name: String,
        /// Where the later output is written.
        location: QueryLocation,
    },
    /// `ESEC-02`: an applicable row policy needs an attribute the security context does not
    /// provide (E4-6.9, E2-5 row 18).
    MissingAttribute(RowFilterError),
    /// `EQRY-03`: an applicable row policy reads the current date or time and the query has no
    /// `reference_time` (E4-6.9b, QRY-2). It carries nothing about the policy, so that no
    /// message can name it (SCY-4a.1).
    MissingReferenceTime,
    /// `E4-02`: a context modifier needs a time key the query does not have (E4-8.6,
    /// CTX-3.1, E2-5 row 19), located at the query metric that reads the context metric.
    MissingTimeKey(QueryLocation),
    /// `E4-03`: the query groups by the `over` field of a semi-additive metric at a grain
    /// finer than its `snapshot_grain` (ADD-4.9, E4-7.8, E2-5 row 19), located at the
    /// `time_grains` entry, else the dimension, else the SQL `SELECT` item.
    SplitSnapshot(QueryLocation),
    /// `E4-04`: a window metric needs a time key the query does not have, has twice or as a
    /// `timestamp` without a time grain, or, for a `trailing` window, has at another grain
    /// (WIN-5.2, WIN-5.4, E2-5 row 19), located at the query metric that reads the window
    /// metric.
    MissingWindowKey(QueryLocation),
    /// The input breaks the contract of the stages before E4. This is a defect of the
    /// compiler, not a query error, so it has no specification code.
    Invariant {
        /// What the input breaks.
        violation: InvariantViolation,
        /// The input element it is found at.
        origin: Origin,
    },
}

impl PlanError {
    /// The diagnostic of the compile error document (PLN-5): `ESEC-02` at `/attributes` of
    /// the security context, `EQRY-03` at `/query` of the query; `None` for an internal error.
    #[must_use]
    pub fn to_diagnostic(&self) -> Option<Diagnostic> {
        match self {
            Self::NameCollision { name, location } => Some(query_diagnostic(
                "E_NAME_COLLISION",
                &name_collision_message(name),
                location,
            )),
            Self::MissingAttribute(error) => error.to_diagnostic(),
            Self::MissingReferenceTime => Some(Diagnostic::new(
                "EQRY-03",
                MISSING_REFERENCE_TIME,
                Some(DiagnosticLocation::new(InputDocument::Query, "/query")),
            )),
            Self::MissingTimeKey(location) => {
                Some(query_diagnostic("E4-02", MISSING_TIME_KEY, location))
            }
            Self::SplitSnapshot(location) => {
                Some(query_diagnostic("E4-03", SPLIT_SNAPSHOT, location))
            }
            Self::MissingWindowKey(location) => {
                Some(query_diagnostic("E4-04", MISSING_WINDOW_KEY, location))
            }
            Self::Invariant { .. } => None,
        }
    }

    /// The internal error `violation` at `origin`.
    pub(crate) fn invariant(violation: InvariantViolation, origin: &Origin) -> Self {
        Self::Invariant {
            violation,
            origin: origin.clone(),
        }
    }
}

impl From<MalformedNode> for PlanError {
    /// The internal error of a plan node E4 built with a schema its operation does not define
    /// (E4-3), at the node's origin.
    fn from(malformed: MalformedNode) -> Self {
        Self::Invariant {
            violation: InvariantViolation::MalformedNode(malformed.error),
            origin: malformed.origin,
        }
    }
}

/// The violation of a plan node built with a schema its operation does not define (E4-3), for a
/// caller that locates it.
pub(crate) fn malformed(MalformedNode { error, .. }: MalformedNode) -> InvariantViolation {
    InvariantViolation::MalformedNode(error)
}

/// The message of `E_NAME_COLLISION` for the result name `name` (QRY-8.4).
fn name_collision_message(name: &str) -> String {
    format!(
        "output name `{name}` is already the name of an earlier column in the JSON result \
         binding, ignoring case; give one of them an alias"
    )
}

/// The diagnostic `code` with `message`, located at the query element `location`.
fn query_diagnostic(code: &str, message: &str, location: &QueryLocation) -> Diagnostic {
    let position = location.position();
    Diagnostic::new(
        code,
        message,
        Some(DiagnosticLocation::with_position(
            InputDocument::Query,
            location.pointer().to_owned(),
            position.and_then(|position| u64::try_from(position.line()).ok()),
            position.and_then(|position| u64::try_from(position.column()).ok()),
        )),
    )
}

/// An input that the stages before E4 never produce, or that needs a later part of E4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvariantViolation {
    /// A plan node whose schema is not the schema its operation defines (E4-3).
    MalformedNode(PlanShapeError),
    /// The query has no branch.
    NoBranch,
    /// Two branches whose `Aggregate` keys differ, or a branch that does not end with its
    /// `Aggregate`, so that they cannot be stitched (E4-5.0a).
    UnstitchableBranches,
    /// A join instance whose relationship the model does not have, or does not match its
    /// step, its parent instance or its column pairs (E3-4.2a); or a relationship of the
    /// usable graph that the model does not have.
    UnknownRelationship,
    /// A scanned dataset that E0 marks unusable, which E2 rules out (E0-4.2a, E2-5 row 12a).
    UnusableDataset,
    /// A scanned dataset with row policies whose row filter was not computed (E4-6.9).
    UnvisitedPolicies,
    /// The home dataset is not in the model.
    UnknownDataset,
    /// A field that is not in the model, or of another dataset than the join instance that
    /// reads it.
    ForeignField,
    /// A field without a type, or whose type is the type of `NULL`.
    UntypedField,
    /// An expression the plan cannot type, which E0.f typed.
    UntypedExpression,
    /// A metric the model does not have, or that E0.g did not classify.
    UnknownMetric,
    /// A component key that names no component of its metric.
    UnknownComponent,
    /// A metric whose aggregates do not match its components (E0G-1.1).
    ComponentMismatch,
    /// A derived metric whose inputs lead back to it, which E0 reports as `E0C-34`
    /// (DER-5.1.4).
    DerivedCycle,
    /// A population that no dataset of the model declares (POP-2).
    UnknownPopulation,
    /// A unit of periods that does not output the period column it is read by (E4-3.12).
    UnknownPeriodColumn,
    /// A context metric that the base of another context metric reads (`E0C-64`), or a
    /// semi-additive branch in a `period_to_date` context query (`E0C-65`).
    ContextMetric,
    /// Context queries other than those the query's context metrics need, in the order of
    /// E4-8.8 (E4-8.2).
    UnplannedContextQuery,
    /// A home dataset whose `source` the catalog schema does not describe.
    UnknownRelation,
    /// A source column, read by a dataset metric, that the catalog relation does not have
    /// (E0D-3).
    UnknownSourceColumn,
    /// A row policy whose condition E0 did not parse.
    UnparsedCondition,
    /// A date range on a field that is neither a date nor a timestamp.
    UnplannableDateRange,
    /// An ordering term on a column the query does not output.
    UnknownOrderColumn,
    /// A column name that is empty.
    EmptyName,
    /// An operand of a set operation without one column per result type, which E2 rules out
    /// (SQN-5.2).
    SetOperandWidth,
    /// A window function that reads a column its input does not have, or whose type is not
    /// known, which E2 and the typing of its block rule out (SQN-6.5).
    UntypedWindowFunction,
    /// A relationship without a key pair, which E0 rules out (E0D-3.1).
    KeylessRelationship,
}

impl fmt::Display for PlanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NameCollision { name, location } => write!(
                formatter,
                "E_NAME_COLLISION: {} at {}",
                name_collision_message(name),
                location.pointer()
            ),
            Self::MissingAttribute(error) => error.fmt(formatter),
            Self::MissingReferenceTime => write!(formatter, "EQRY-03: {MISSING_REFERENCE_TIME}"),
            Self::MissingTimeKey(location) => {
                write!(
                    formatter,
                    "E4-02: {MISSING_TIME_KEY} at {}",
                    location.pointer()
                )
            }
            Self::MissingWindowKey(location) => {
                write!(
                    formatter,
                    "E4-04: {MISSING_WINDOW_KEY} at {}",
                    location.pointer()
                )
            }
            Self::SplitSnapshot(location) => {
                write!(
                    formatter,
                    "E4-03: {SPLIT_SNAPSHOT} at {}",
                    location.pointer()
                )
            }
            Self::Invariant { violation, origin } => {
                let pointer = match origin {
                    Origin::Query(location) => location.pointer(),
                    Origin::Model(location) => location.pointer.as_str(),
                };
                write!(formatter, "internal error {violation:?} at {pointer}")
            }
        }
    }
}

impl std::error::Error for PlanError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e4_9_3_a_json_name_collision_is_e_name_collision_at_the_later_output() {
        let error = PlanError::NameCollision {
            name: "orders.total_amount".to_owned(),
            location: QueryLocation::new("/query/metrics/1", None),
        };
        let diagnostic = error.to_diagnostic().unwrap();
        assert_eq!(diagnostic.code, "E_NAME_COLLISION");
        assert!(diagnostic.message.contains("orders.total_amount"));
        let text = error.to_string();
        assert!(text.starts_with("E_NAME_COLLISION: "), "{text}");
        assert!(text.ends_with(" at /query/metrics/1"), "{text}");
    }

    #[test]
    fn e4_3_a_malformed_node_is_an_internal_error_at_its_origin() {
        let origin = Origin::Query(QueryLocation::new("/query", None));
        let node = || MalformedNode {
            error: PlanShapeError::TooFewInputs,
            origin: origin.clone(),
        };
        let violation = InvariantViolation::MalformedNode(PlanShapeError::TooFewInputs);
        assert_eq!(malformed(node()), violation);
        assert_eq!(
            PlanError::from(node()),
            PlanError::invariant(violation, &origin)
        );
    }
}
