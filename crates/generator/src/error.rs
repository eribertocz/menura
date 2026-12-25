//! Why E6 stopped: the plan holds a value the dialect cannot express (`E6-01`), or the plan,
//! the model, the query or the security context breaks the contract of the stage that built
//! it. One error type for every dialect (S4).

use std::fmt;

use menura_representations::origin::Origin;

/// How the input of E6 breaks the contract of the stages before it. Each one is a defect of
/// the stage that built the plan, not a query error, so it has no specification code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvariantViolation {
    /// A node the generator does not generate (VS-1).
    NodeOutsideSlice,
    /// An expression construct the 0.3.0 generator does not translate.
    ExpressionOutsideSlice,
    /// A `Scan` of a dataset the model does not have.
    UnknownDataset,
    /// A dataset `source` that names no relation of the catalog schema.
    UnknownRelation,
    /// A dataset `source` that is neither a query nor a qualified name (E6-4.3).
    MalformedSource,
    /// A `Scan` column that names no field of its dataset.
    UnknownField,
    /// A field without an expression tree.
    FieldWithoutExpression,
    /// A qualified reference: plan expressions name input columns only.
    QualifiedReference,
    /// A reference to a column the input node does not produce.
    UnknownColumn,
    /// An operand whose type the generator needs and cannot find (E6-5.2, E6-7.6).
    UntypedOperand,
    /// A column or value of a type without a name in the dialect (E6-5.6, E6-7.2).
    UnsupportedType,
    /// `USER_ATTRIBUTE('name')` of an attribute the model does not declare.
    UndeclaredAttribute,
    /// `USER_ATTRIBUTE('name')` of an attribute the security context does not provide
    /// (`ESEC-02` is E4's to report, E4-6.9).
    MissingAttribute,
    /// A list attribute outside `x [NOT] IN (USER_ATTRIBUTE('name'))` (SCY-4.1).
    MisplacedListAttribute,
    /// A function call whose arguments do not match its function (E0F-10), or whose literal
    /// argument is not a literal integer.
    MalformedFunctionCall,
    /// `CURRENT_DATE`, `CURRENT_TIME` or `CURRENT_TIMESTAMP` in a query without a reference
    /// time (`EQRY-03` is E1's to report, E0F-2.3).
    MissingReferenceTime,
    /// A float literal without a finite value.
    NonFiniteFloat,
    /// A `Join` without key pairs (E4-3.2).
    JoinWithoutKeys,
    /// A `Join` key pair whose two types have no common type (E0F-3.1, E6-4.13).
    IncompatibleJoinKeys,
    /// A column of the right side of a left `Join` that the plan marks as not nullable
    /// (PLN-1).
    NonNullableJoinedColumn,
    /// A `Join` column that both inputs produce.
    AmbiguousColumn,
    /// A `Deduplicate` without identity columns (E4-4.0f).
    EmptyIdentity,
    /// A `SemiJoin` without key equalities (E4-3.4).
    EmptyJoinCondition,
    /// A `SemiJoin` along a relationship the model does not have.
    UnknownRelationship,
    /// A `Stitch` column whose branch index names no branch of the node (E4-3.7).
    UnknownBranch,
    /// A `Snapshot` rule that ADD-5.1.5 forbids for its `over`: `first`, `last` or
    /// `nulls: as_missing` across a field that is not a time field.
    SnapshotOutsideRule,
    /// A final node whose columns do not match the output columns of the query (E1-5).
    ResultColumnMismatch,
    /// A recomposed component whose call is not the one its recomposition reads, or that has a
    /// filter (SUM-3.1).
    MalformedRecomposition,
}

/// The error of E6.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenerateError {
    /// `E6-01`: the plan reads, computes or returns a value the dialect cannot express
    /// (E6-7.12), located at the first query element whose evaluation needs it, or at the
    /// dataset that holds the model expression that needs it.
    InexpressibleType {
        /// The query element, or the dataset in the model.
        origin: Origin,
        /// The element as `field:`, `metric:` or `dataset:` and its name, when it is one.
        subject: Option<String>,
    },
    /// `E6-01`: an outer join of a SQL-form query whose `ON` condition the dialect cannot
    /// join on (SQJ-8.2), located at the relation it joins.
    InexpressibleJoin {
        /// The relation the join names, in the query.
        origin: Origin,
        /// Its exposed name, as the query writes it.
        relation: String,
    },
    /// `E6-01`: the plan reads a dataset whose relation `source` has three or more parts,
    /// which the dialect cannot name (E6-7.1), located at that dataset in the model.
    InexpressibleSource {
        /// The dataset in the model.
        origin: Origin,
        /// The name of the dataset.
        dataset: String,
    },
    /// `E_UNSUPPORTED_QUERY`: two output columns of the same name (E6-7.17), located at the
    /// later output of the first such pair.
    EqualOutputNames {
        /// The later output of the pair, in the query.
        origin: Origin,
        /// Its result name.
        name: String,
    },
    /// The input breaks the contract of the stages before E6. This is a defect of the
    /// compiler, not a query error, so it has no specification code.
    Invariant {
        /// What the input breaks.
        violation: InvariantViolation,
        /// The origin of the plan node where it is.
        origin: Origin,
    },
}

impl GenerateError {
    /// The error `violation` in the node that comes from `origin`.
    #[must_use]
    pub fn new(violation: InvariantViolation, origin: &Origin) -> Self {
        Self::Invariant {
            violation,
            origin: origin.clone(),
        }
    }

    /// What the input breaks, for an internal error; `None` for `E6-01`.
    #[must_use]
    pub fn violation(&self) -> Option<InvariantViolation> {
        match self {
            Self::InexpressibleType { .. }
            | Self::InexpressibleSource { .. }
            | Self::InexpressibleJoin { .. }
            | Self::EqualOutputNames { .. } => None,
            Self::Invariant { violation, .. } => Some(*violation),
        }
    }

    /// The origin of the element where the error is.
    #[must_use]
    pub fn origin(&self) -> &Origin {
        match self {
            Self::InexpressibleType { origin, .. }
            | Self::InexpressibleSource { origin, .. }
            | Self::InexpressibleJoin { origin, .. }
            | Self::EqualOutputNames { origin, .. }
            | Self::Invariant { origin, .. } => origin,
        }
    }
}

impl InvariantViolation {
    /// What the input breaks, in English.
    fn description(self) -> &'static str {
        match self {
            Self::NodeOutsideSlice => "a node the generator does not generate",
            Self::ExpressionOutsideSlice => {
                "an expression construct the generator does not translate"
            }
            Self::UnknownDataset => "a scan of a dataset the model does not have",
            Self::UnknownRelation => {
                "a dataset source that names no relation of the catalog schema"
            }
            Self::MalformedSource => {
                "a dataset source that is neither a query nor a qualified name"
            }
            Self::UnknownField => "a scan column that names no field of its dataset",
            Self::FieldWithoutExpression => "a field without an expression tree",
            Self::QualifiedReference => "a qualified reference in a plan expression",
            Self::UnknownColumn => "a reference to a column the input node does not produce",
            Self::UntypedOperand => "an operand without a type",
            Self::UnsupportedType => "a type without a name in the dialect",
            Self::UndeclaredAttribute => "a user attribute the model does not declare",
            Self::MissingAttribute => "a user attribute the security context does not provide",
            Self::MisplacedListAttribute => "a list attribute outside an IN list",
            Self::MalformedFunctionCall => {
                "a function call whose arguments do not match its function"
            }
            Self::MissingReferenceTime => {
                "a current date or time in a query without a reference time"
            }
            Self::NonFiniteFloat => "a float literal without a finite value",
            Self::JoinWithoutKeys => "a join without key pairs",
            Self::IncompatibleJoinKeys => "a join key pair without a common type",
            Self::NonNullableJoinedColumn => {
                "a column of the right side of a left join marked as not nullable"
            }
            Self::AmbiguousColumn => "a join column that both inputs produce",
            Self::EmptyIdentity => "a deduplication without identity columns",
            Self::EmptyJoinCondition => "a semi-join without key equalities",
            Self::UnknownRelationship => "a semi-join along a relationship the model does not have",
            Self::UnknownBranch => "a stitch column that names no branch of the node",
            Self::SnapshotOutsideRule => "a snapshot rule its over does not allow",
            Self::ResultColumnMismatch => {
                "a final node whose columns do not match the output columns of the query"
            }
            Self::MalformedRecomposition => {
                "a recomposed component that does not match its recomposition"
            }
        }
    }
}

impl fmt::Display for InvariantViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.description())
    }
}

impl std::error::Error for InvariantViolation {}

/// The JSON Pointer of `origin`, in the query or in the model.
fn pointer(origin: &Origin) -> &str {
    match origin {
        Origin::Query(location) => location.pointer(),
        Origin::Model(location) => &location.pointer,
    }
}

impl fmt::Display for GenerateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = pointer(self.origin());
        match self {
            Self::InexpressibleType { subject, .. } => match subject {
                Some(subject) => write!(
                    formatter,
                    "E6-01 at {at}: {subject} needs a type the dialect cannot express"
                ),
                None => write!(
                    formatter,
                    "E6-01 at {at}: a value of a type the dialect cannot express"
                ),
            },
            Self::InexpressibleJoin { relation, .. } => write!(
                formatter,
                "E6-01 at {at}: the dialect cannot join {relation} on its condition"
            ),
            Self::InexpressibleSource { dataset, .. } => write!(
                formatter,
                "E6-01 at {at}: the dialect cannot name the source of dataset {dataset}"
            ),
            Self::EqualOutputNames { name, .. } => write!(
                formatter,
                "E_UNSUPPORTED_QUERY at {at}: two output columns are named {name}"
            ),
            Self::Invariant { violation, .. } => {
                write!(formatter, "internal error at {at}: {violation}")
            }
        }
    }
}

impl std::error::Error for GenerateError {}

#[cfg(test)]
mod tests {
    use menura_representations::origin::{Origin, QueryLocation};

    use super::{GenerateError, InvariantViolation};

    fn origin() -> Origin {
        Origin::Query(QueryLocation::new("/query/select/0", None))
    }

    #[test]
    fn an_e6_01_error_displays_its_code_and_location() {
        let error = GenerateError::InexpressibleSource {
            origin: origin(),
            dataset: "orders".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "E6-01 at /query/select/0: the dialect cannot name the source of dataset orders"
        );
    }

    #[test]
    fn an_invariant_error_displays_its_violation_as_a_std_error() {
        let error = GenerateError::new(InvariantViolation::JoinWithoutKeys, &origin());
        let error: &dyn std::error::Error = &error;
        assert_eq!(
            error.to_string(),
            "internal error at /query/select/0: a join without key pairs"
        );
    }
}
