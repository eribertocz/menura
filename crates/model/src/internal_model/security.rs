//! The security of the model: roles, attributes, dataset access and row policies (E0H-2
//! "Security", SCY-2 to SCY-4).

use std::ops::Deref;

use super::common::{NormalizedName, SourceLocation};
use crate::expression::Expression;

/// A role of the security context, compared as an exact string (SCY-2).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoleName(String);

impl RoleName {
    /// The role `name`.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// The role as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The `security_context` of the model (SCY-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityContext {
    /// The declared roles, ordered by name.
    pub roles: Vec<RoleName>,
    /// The declared attributes, ordered by name.
    pub attributes: Vec<SecurityAttribute>,
}

/// One declared attribute of the security context (SCY-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityAttribute {
    /// The name, as written.
    pub name: String,
    /// The type (SCY-2.2).
    pub attribute_type: AttributeType,
}

/// The type of an attribute (SCY-2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttributeType {
    /// One value.
    Scalar(ScalarType),
    /// `list<…>`: a list of values.
    List(ScalarType),
}

/// The type of one attribute value (SCY-2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScalarType {
    /// `string`.
    Text,
    /// `integer`.
    Integer,
    /// `decimal(p,s)`.
    Decimal {
        /// Total digits.
        precision: u8,
        /// Digits after the point.
        scale: u8,
    },
    /// `date`.
    Date,
    /// `boolean`.
    Boolean,
}

/// The access of one dataset (SCY-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatasetAccess {
    /// The mode, with its roles.
    pub mode: AccessMode,
    /// The field restrictions (SCY-3.1), in the order written.
    pub fields: Vec<FieldRestriction>,
}

/// The `mode` of a dataset's access (SCY-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessMode {
    /// `authenticated`.
    Authenticated,
    /// `roles`, ordered by name.
    Roles(Vec<RoleName>),
    /// `internal`: only on summaries.
    Internal,
}

/// One item of `access.fields` (SCY-3.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldRestriction {
    /// The restricted fields, ordered by name.
    pub fields: Vec<NormalizedName>,
    /// The roles they are restricted to, ordered by name.
    pub roles: Vec<RoleName>,
}

/// The row policies of a dataset, ordered by name (SCY-4, E0H-1.4). The order is established
/// when the collection is built, so that every reader, such as the row filter that reads the
/// policies in CON-5 order of their names (E4-6.9), can rely on it.
///
/// ```
/// use menura_model::internal_model::{RowPolicies, RowPolicy, SourceLocation};
///
/// let policy = |name: &str| RowPolicy {
///     name: name.to_owned(),
///     condition: None,
///     roles: None,
///     exempt_roles: None,
///     id: None,
///     location: SourceLocation { pointer: String::new(), line: 1, column: 1 },
/// };
/// let policies = RowPolicies::new(vec![policy("beta"), policy("alpha")]);
/// let names: Vec<&str> = policies.iter().map(|policy| policy.name.as_str()).collect();
/// assert_eq!(names, ["alpha", "beta"]);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowPolicies(Vec<RowPolicy>);

impl RowPolicies {
    /// `policies`, ordered by name. The sort is stable.
    #[must_use]
    pub fn new(mut policies: Vec<RowPolicy>) -> Self {
        policies.sort_by(|left, right| left.name.cmp(&right.name));
        Self(policies)
    }
}

impl Deref for RowPolicies {
    type Target = [RowPolicy];

    fn deref(&self) -> &[RowPolicy] {
        &self.0
    }
}

impl FromIterator<RowPolicy> for RowPolicies {
    fn from_iter<Policies: IntoIterator<Item = RowPolicy>>(policies: Policies) -> Self {
        Self::new(policies.into_iter().collect())
    }
}

impl<'policies> IntoIterator for &'policies RowPolicies {
    type Item = &'policies RowPolicy;
    type IntoIter = std::slice::Iter<'policies, RowPolicy>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// One row policy of a dataset (SCY-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowPolicy {
    /// The name, as written: unique in the model.
    pub name: String,
    /// The normalized tree of `condition`, which E0.f parsed and typed (SCY-5.1.6).
    pub condition: Option<Expression>,
    /// The roles the policy grants rows to, ordered by name; `None` when absent.
    pub roles: Option<Vec<RoleName>>,
    /// The roles the policy does not apply to, ordered by name; `None` when absent.
    pub exempt_roles: Option<Vec<RoleName>>,
    /// The stable id of its `row_access` entry, exactly as declared; `None` when absent
    /// (SID-2). It changes no compilation result (SID-1.1).
    pub id: Option<String>,
    /// Where the entry of ours that declares it is written.
    pub location: SourceLocation,
}
