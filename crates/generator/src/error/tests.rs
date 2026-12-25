//! The messages of the E6 errors: every variant displays its code, location and subject.

use menura_model::internal_model::SourceLocation;
use menura_representations::origin::{Origin, QueryLocation};

use super::{GenerateError, InvariantViolation};

fn query_origin() -> Origin {
    Origin::Query(QueryLocation::new("/query/select/0", None))
}

fn model_origin() -> Origin {
    Origin::Model(SourceLocation {
        pointer: "/semantic_model/0/datasets/1".to_owned(),
        line: 4,
        column: 7,
    })
}

#[test]
fn every_generate_error_displays_its_code_location_and_subject() {
    let cases = [
        (
            GenerateError::InexpressibleType {
                origin: query_origin(),
                subject: Some("metric:revenue".to_owned()),
            },
            "E6-01 at /query/select/0: metric:revenue needs a type the dialect cannot express",
        ),
        (
            GenerateError::InexpressibleType {
                origin: query_origin(),
                subject: None,
            },
            "E6-01 at /query/select/0: a value of a type the dialect cannot express",
        ),
        (
            GenerateError::InexpressibleJoin {
                origin: query_origin(),
                relation: "o".to_owned(),
            },
            "E6-01 at /query/select/0: the dialect cannot join o on its condition",
        ),
        (
            GenerateError::InexpressibleSource {
                origin: model_origin(),
                dataset: "orders".to_owned(),
            },
            "E6-01 at /semantic_model/0/datasets/1: the dialect cannot name the source of dataset orders",
        ),
        (
            GenerateError::EqualOutputNames {
                origin: query_origin(),
                name: "total".to_owned(),
            },
            "E_UNSUPPORTED_QUERY at /query/select/0: two output columns are named total",
        ),
        (
            GenerateError::new(InvariantViolation::JoinWithoutKeys, &query_origin()),
            "internal error at /query/select/0: a join without key pairs",
        ),
    ];
    for (error, expected) in cases {
        let error: &dyn std::error::Error = &error;
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn every_invariant_violation_displays_what_the_input_breaks() {
    let cases = [
        (
            InvariantViolation::NodeOutsideSlice,
            "a node the generator does not generate",
        ),
        (
            InvariantViolation::ExpressionOutsideSlice,
            "an expression construct the generator does not translate",
        ),
        (
            InvariantViolation::UnknownDataset,
            "a scan of a dataset the model does not have",
        ),
        (
            InvariantViolation::UnknownRelation,
            "a dataset source that names no relation of the catalog schema",
        ),
        (
            InvariantViolation::MalformedSource,
            "a dataset source that is neither a query nor a qualified name",
        ),
        (
            InvariantViolation::UnknownField,
            "a scan column that names no field of its dataset",
        ),
        (
            InvariantViolation::FieldWithoutExpression,
            "a field without an expression tree",
        ),
        (
            InvariantViolation::QualifiedReference,
            "a qualified reference in a plan expression",
        ),
        (
            InvariantViolation::UnknownColumn,
            "a reference to a column the input node does not produce",
        ),
        (
            InvariantViolation::UntypedOperand,
            "an operand without a type",
        ),
        (
            InvariantViolation::UnsupportedType,
            "a type without a name in the dialect",
        ),
        (
            InvariantViolation::UndeclaredAttribute,
            "a user attribute the model does not declare",
        ),
        (
            InvariantViolation::MissingAttribute,
            "a user attribute the security context does not provide",
        ),
        (
            InvariantViolation::MisplacedListAttribute,
            "a list attribute outside an IN list",
        ),
        (
            InvariantViolation::MalformedFunctionCall,
            "a function call whose arguments do not match its function",
        ),
        (
            InvariantViolation::MissingReferenceTime,
            "a current date or time in a query without a reference time",
        ),
        (
            InvariantViolation::NonFiniteFloat,
            "a float literal without a finite value",
        ),
        (
            InvariantViolation::JoinWithoutKeys,
            "a join without key pairs",
        ),
        (
            InvariantViolation::IncompatibleJoinKeys,
            "a join key pair without a common type",
        ),
        (
            InvariantViolation::NonNullableJoinedColumn,
            "a column of the right side of a left join marked as not nullable",
        ),
        (
            InvariantViolation::AmbiguousColumn,
            "a join column that both inputs produce",
        ),
        (
            InvariantViolation::EmptyIdentity,
            "a deduplication without identity columns",
        ),
        (
            InvariantViolation::EmptyJoinCondition,
            "a semi-join without key equalities",
        ),
        (
            InvariantViolation::UnknownRelationship,
            "a semi-join along a relationship the model does not have",
        ),
        (
            InvariantViolation::UnknownBranch,
            "a stitch column that names no branch of the node",
        ),
        (
            InvariantViolation::SnapshotOutsideRule,
            "a snapshot rule its over does not allow",
        ),
        (
            InvariantViolation::ResultColumnMismatch,
            "a final node whose columns do not match the output columns of the query",
        ),
        (
            InvariantViolation::MalformedRecomposition,
            "a recomposed component that does not match its recomposition",
        ),
    ];
    for (violation, expected) in cases {
        let violation: &dyn std::error::Error = &violation;
        assert_eq!(violation.to_string(), expected);
    }
}
