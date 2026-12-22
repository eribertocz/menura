//! The row access of one dataset for one user, computed once (E4-6.13): the row filter
//! `G AND R` (E4-6.2 to E4-6.4), the applicable set, and the check that every applicable
//! policy has its attributes (E4-6.9, SEC-3.4).

mod error;

pub use error::RowFilterError;

use menura_model::expression::{BinaryOperator, Expression, Literal};
use menura_model::internal_model::{Dataset, RoleName, RowPolicy};

use crate::context::AdmittedSecurityContext;
use crate::role::Role;
use crate::walk::children;

/// The row access of one dataset for one user, computed once per compilation (E4-6.13): the
/// row filter `G AND R` and the applicable set, together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowAccess<'model> {
    filter: Expression,
    applicable: Vec<&'model RowPolicy>,
    explained: Vec<&'model RowPolicy>,
}

impl<'model> RowAccess<'model> {
    /// The row filter `G AND R` of the dataset for the user (E4-6.2 to E4-6.4).
    #[must_use]
    pub fn filter(&self) -> &Expression {
        &self.filter
    }

    /// The applicable set (E4-6.13): the policies that remain after exemption and either have
    /// no `roles` or list one of the user's roles, in CON-5 order of their names. Under no
    /// grant (E4-6.4) it holds only the policies without `roles`.
    #[must_use]
    pub fn applicable(&self) -> &[&'model RowPolicy] {
        &self.applicable
    }

    /// The policies the `E4-6.10` explanation entries name (E4-6.13, PLN-7.3), in CON-5 order of
    /// their names: the applicable set, and under no grant (E4-6.4) also the role-scoped
    /// policies the user is not exempt from, which make `G` the constant `FALSE`.
    #[must_use]
    pub fn explained(&self) -> &[&'model RowPolicy] {
        &self.explained
    }
}

/// The row access of `dataset` for the user of `context` (E4-6.13), or `None` when the dataset
/// has no policy.
///
/// The policies are read in CON-5 order of their names (E4-6.9), the order E0.h stores
/// `dataset.row_policies` in (E0H-1.4). The policies the user is exempt from are dropped
/// (E4-6.3); `R` is the AND of the remaining policies without `roles`, TRUE if none; `G` is
/// the OR of the remaining policies that grant one of the user's roles, TRUE when the dataset
/// has no role-scoped policy or the user is exempt from all of them, and the constant FALSE
/// when none grants (E4-6.4). Conditions keep `USER_ATTRIBUTE('name')`: values reach SQL only
/// as bound parameters (SEC-3.5), so an empty list stays `x IN (USER_ATTRIBUTE('a'))`
/// (E4-6.9a).
///
/// # Errors
///
/// [`RowFilterError::MissingAttribute`] (`ESEC-02`) for the first attribute an applicable
/// policy reads that the context does not provide, in policy name order and then in order of
/// appearance (E4-6.9); [`RowFilterError::UnparsedCondition`] for a policy whose condition E0
/// did not parse, which no loaded model holds.
pub fn row_access<'model>(
    dataset: &'model Dataset,
    context: &AdmittedSecurityContext,
) -> Result<Option<RowAccess<'model>>, RowFilterError> {
    if dataset.row_policies.is_empty() {
        return Ok(None);
    }
    let user_roles = context.roles();
    let mut by_name: Vec<&RowPolicy> = dataset.row_policies.iter().collect();
    by_name.sort_by(|left, right| left.name.cmp(&right.name));
    let remaining: Vec<&RowPolicy> = by_name
        .into_iter()
        .filter(|policy| !holds_any(user_roles, policy.exempt_roles.as_deref()))
        .collect();
    let applicable: Vec<&RowPolicy> = remaining
        .iter()
        .copied()
        .filter(|policy| {
            policy
                .roles
                .as_deref()
                .is_none_or(|granted| holds_any(user_roles, Some(granted)))
        })
        .collect();
    check_attributes(&applicable, context)?;
    let restrictions = conditions(applicable.iter().filter(|policy| policy.roles.is_none()))?;
    let grants = conditions(applicable.iter().filter(|policy| policy.roles.is_some()))?;
    let no_grant = grants.is_empty() && remaining.iter().any(|policy| policy.roles.is_some());
    let grant = match combine(BinaryOperator::Or, grants) {
        Some(grant) => grant,
        None => boolean(!no_grant),
    };
    let restriction = combine(BinaryOperator::And, restrictions).unwrap_or_else(|| boolean(true));
    let explained = if no_grant {
        remaining
    } else {
        applicable.clone()
    };
    Ok(Some(RowAccess {
        filter: binary(BinaryOperator::And, grant, restriction),
        applicable,
        explained,
    }))
}

/// Whether the user holds one of `roles`.
fn holds_any(user_roles: &[Role], roles: Option<&[RoleName]>) -> bool {
    roles.is_some_and(|roles| {
        roles
            .iter()
            .any(|role| user_roles.iter().any(|held| held.as_str() == role.as_str()))
    })
}

/// Fails on the first attribute of an applicable policy that `context` does not provide.
fn check_attributes(
    applicable: &[&RowPolicy],
    context: &AdmittedSecurityContext,
) -> Result<(), RowFilterError> {
    for policy in applicable {
        let condition = condition(policy)?;
        if let Some(missing) = attributes(condition)
            .into_iter()
            .find(|name| !context.attributes().contains_key(*name))
        {
            return Err(RowFilterError::MissingAttribute {
                attribute: missing.to_owned(),
            });
        }
    }
    Ok(())
}

/// The conditions of `policies`, in order.
fn conditions<'policy>(
    policies: impl Iterator<Item = &'policy &'policy RowPolicy>,
) -> Result<Vec<Expression>, RowFilterError> {
    policies.map(|policy| condition(policy).cloned()).collect()
}

/// The parsed condition of `policy`.
fn condition(policy: &RowPolicy) -> Result<&Expression, RowFilterError> {
    policy
        .condition
        .as_ref()
        .ok_or_else(|| RowFilterError::UnparsedCondition {
            location: policy.location.clone(),
        })
}

/// The attribute names `expression` reads, in order of appearance.
fn attributes(expression: &Expression) -> Vec<&str> {
    let mut found = Vec::new();
    if let Expression::UserAttribute(name) = expression {
        found.push(name.as_str());
    }
    for child in children(expression) {
        found.extend(attributes(child));
    }
    found
}

/// `terms` joined by `operator`, left to right; `None` when there is none.
fn combine(operator: BinaryOperator, terms: Vec<Expression>) -> Option<Expression> {
    terms
        .into_iter()
        .reduce(|left, right| binary(operator, left, right))
}

fn binary(operator: BinaryOperator, left: Expression, right: Expression) -> Expression {
    Expression::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn boolean(value: bool) -> Expression {
    Expression::Literal(Literal::Boolean(value))
}
