//! Hand-built row policies, datasets and users shared by the row-policy tests.

// `cfg(test)` marks the helpers as test code, where `expect` is allowed (clippy.toml).
#![cfg(test)]

use menura_model::expression::{BinaryOperator, Expression, Identifier, Literal, Reference};
use menura_model::internal_model::{
    Dataset, Descriptions, NormalizedName, RoleName, RowPolicy, ScalarType, SecurityContext,
    SourceLocation,
};
use menura_security::{AdmittedSecurityContext, admit_security_context};

use super::{declarations, document, list, scalar};

/// The source location every hand-built policy and dataset carries.
pub(crate) fn location() -> SourceLocation {
    SourceLocation {
        pointer: "/semantic_model/0/datasets/0/custom_extensions/0/data".to_owned(),
        line: 1,
        column: 1,
    }
}

/// The role names `names`.
pub(crate) fn roles(names: &[&str]) -> Vec<RoleName> {
    names.iter().map(|name| RoleName::new(name)).collect()
}

/// The row policy `name` with `condition`, its `roles` and its `exempt_roles`.
pub(crate) fn policy(
    name: &str,
    condition: Expression,
    granted: Option<Vec<RoleName>>,
    exempt: Option<Vec<RoleName>>,
) -> RowPolicy {
    RowPolicy {
        name: name.to_owned(),
        condition: Some(condition),
        roles: granted,
        exempt_roles: exempt,
        id: None,
        location: location(),
    }
}

/// The dataset `ORDERS` with `policies`.
pub(crate) fn dataset(policies: Vec<RowPolicy>) -> Dataset {
    Dataset {
        name: NormalizedName::new("ORDERS"),
        source: "main.orders".to_owned(),
        fields: Vec::new(),
        metrics: Vec::new(),
        primary_key: Vec::new(),
        unique_keys: Vec::new(),
        access: None,
        row_policies: menura_model::internal_model::RowPolicies::new(policies),
        populations: Vec::new(),
        summary: false,
        descriptions: Descriptions::default(),
        query_errors: Vec::new(),
        location: location(),
    }
}

/// A reference to the field `name`.
pub(crate) fn field(name: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: None,
        name: Identifier::regular(name).expect("a regular identifier"),
    })
}

/// The user attribute `name`.
pub(crate) fn attribute(name: &str) -> Expression {
    Expression::UserAttribute(name.to_owned())
}

/// `left = right`.
pub(crate) fn equals(left: Expression, right: Expression) -> Expression {
    binary(BinaryOperator::Equal, left, right)
}

/// `left <operator> right`.
pub(crate) fn binary(operator: BinaryOperator, left: Expression, right: Expression) -> Expression {
    Expression::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

/// `left AND right`.
pub(crate) fn and(left: Expression, right: Expression) -> Expression {
    binary(BinaryOperator::And, left, right)
}

/// `left OR right`.
pub(crate) fn or(left: Expression, right: Expression) -> Expression {
    binary(BinaryOperator::Or, left, right)
}

/// The boolean literal `value`.
pub(crate) fn boolean(value: bool) -> Expression {
    Expression::Literal(Literal::Boolean(value))
}

/// `operand IN (item)`, or `NOT IN` when `negated`.
pub(crate) fn in_list(operand: Expression, item: Expression, negated: bool) -> Expression {
    Expression::InList {
        operand: Box::new(operand),
        list: vec![item],
        negated,
    }
}

/// The roles and attributes the model declares.
pub(crate) fn model_declarations() -> SecurityContext {
    declarations(
        &["admin", "analyst", "auditor", "manager"],
        &[
            ("region", scalar(ScalarType::Text)),
            ("regions", list(ScalarType::Text)),
            ("team", scalar(ScalarType::Text)),
        ],
    )
}

/// The admitted security context of a user with `roles` and `attributes` (JSON texts).
pub(crate) fn user(roles: &str, attributes: &str) -> AdmittedSecurityContext {
    admit_security_context(&document(roles, attributes), Some(&model_declarations()))
        .expect("an admissible security context")
}

/// The policy `region_scope`: `region = user.region`.
pub(crate) fn region_policy(
    granted: Option<Vec<RoleName>>,
    exempt: Option<Vec<RoleName>>,
) -> RowPolicy {
    policy(
        "region_scope",
        equals(field("region"), attribute("region")),
        granted,
        exempt,
    )
}

/// The policy `team_scope`: `team = user.team`.
pub(crate) fn team_policy(granted: Option<Vec<RoleName>>) -> RowPolicy {
    policy(
        "team_scope",
        equals(field("team"), attribute("team")),
        granted,
        None,
    )
}
