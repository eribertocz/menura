//! The generated input set of T9 as data: the model's datasets with their rows, relationships
//! and row policies, the security context and the query. The documents are rendered from it
//! (`render`), and the reference evaluation reads it (`reference`). Kept as JSON in the
//! failure corpus (T10).

use serde::{Deserialize, Serialize};

/// The kind of a generated field (T9: integer, decimal, text and date).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// A 64-bit integer.
    Integer,
    /// A `DECIMAL(10, 2)`.
    Decimal,
    /// A text.
    Text,
    /// A date.
    Date,
}

/// A value of a generated row, a literal or an attribute value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// SQL NULL.
    Null,
    /// An integer.
    Integer(i64),
    /// A decimal with two digits after the point, as its number of hundredths.
    Decimal(i64),
    /// A text.
    Text(String),
    /// A date of 2026, as its day of the year counted from 1.
    Date(u16),
}

/// A field of a dataset: a column of its relation with the same name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    /// The field and column name.
    pub name: String,
    /// The kind of its values.
    pub kind: FieldKind,
    /// Whether the column may hold NULL.
    pub nullable: bool,
}

/// A comparison operator of a policy condition or a query filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    /// `=`.
    Equal,
    /// `<>`.
    NotEqual,
    /// `<`.
    Less,
    /// `>=`.
    GreaterOrEqual,
}

/// The condition of a row policy (T9): a field compared with a literal or with a scalar
/// attribute, or a field tested against a list attribute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// `field <operator> literal`.
    Literal {
        /// The field compared.
        field: String,
        /// The operator.
        operator: Operator,
        /// The literal, never NULL.
        literal: Value,
    },
    /// `field <operator> USER_ATTRIBUTE('attribute')`, a scalar attribute.
    Attribute {
        /// The field compared.
        field: String,
        /// The operator.
        operator: Operator,
        /// The scalar attribute.
        attribute: String,
    },
    /// `field [NOT] IN (USER_ATTRIBUTE('attribute'))`, a list attribute.
    InList {
        /// The field tested.
        field: String,
        /// The list attribute.
        attribute: String,
        /// Whether the test is `NOT IN`.
        negated: bool,
    },
}

/// A row policy of a dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policy {
    /// The policy name.
    pub name: String,
    /// The condition.
    pub condition: Condition,
    /// The roles the policy is scoped to; empty for a policy without `roles`.
    pub roles: Vec<String>,
    /// The roles exempt from the policy.
    pub exempt_roles: Vec<String>,
}

/// A dataset, its relation and its rows. Its first field is `id`, its primary key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dataset {
    /// The dataset name, also the table name in schema `generated`.
    pub name: String,
    /// The fields, `id` first.
    pub fields: Vec<Field>,
    /// The rows, one value per field in field order.
    pub rows: Vec<Vec<Value>>,
    /// The row policies, in declaration order.
    pub policies: Vec<Policy>,
}

/// A single-column many-to-one relationship from a foreign key to the `id` of another dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relationship {
    /// The relationship name.
    pub name: String,
    /// The dataset holding the foreign key.
    pub from: String,
    /// The foreign-key field of `from`.
    pub from_field: String,
    /// The dataset the key refers to, by its `id`.
    pub to: String,
}

/// A metric of the model: one aggregate over a field of its home dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metric {
    /// The metric name.
    pub name: String,
    /// The aggregate function: `SUM`, `COUNT`, `MIN` or `MAX`.
    pub function: String,
    /// The home dataset.
    pub dataset: String,
    /// The aggregated field.
    pub field: String,
}

/// An attribute of the model's security context declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attribute {
    /// The attribute name.
    pub name: String,
    /// The kind of its value, or of each item of a list.
    pub kind: FieldKind,
    /// Whether the attribute is a list.
    pub list: bool,
}

/// The value of one attribute in the security context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeValue {
    /// A scalar value, never NULL.
    Scalar(Value),
    /// A list of values, possibly empty.
    List(Vec<Value>),
}

/// The security context: the user's roles and a value for every declared attribute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityContext {
    /// The roles, a subset of the model's.
    pub roles: Vec<String>,
    /// Every declared attribute with its value, in declaration order.
    pub attributes: Vec<(String, AttributeValue)>,
}

/// A dimension filter of a query: `dataset.field <operator> literal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DimensionFilter {
    /// The dimension, as `dataset.field`.
    pub dimension: String,
    /// The operator.
    pub operator: Operator,
    /// The literal, never NULL.
    pub literal: Value,
}

/// The query of an input set, in one of the two forms (T9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Query {
    /// The JSON form (QRY-3): dimensions as `dataset.field`, metrics by name, and an optional
    /// dimension filter.
    Semantic {
        /// The dimensions.
        dimensions: Vec<String>,
        /// The metric names.
        metrics: Vec<String>,
        /// The filter, if any.
        filter: Option<DimensionFilter>,
    },
    /// The SQL form (QRY-5): `SELECT … GROUP BY` over one relation.
    Sql {
        /// The dataset read.
        dataset: String,
        /// The fields grouped by.
        group_by: Vec<String>,
        /// The metric names, each read with `AGG`.
        metrics: Vec<String>,
    },
}

/// One generated input set (T9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputSet {
    /// The datasets, in declaration order.
    pub datasets: Vec<Dataset>,
    /// The relationships, in declaration order.
    pub relationships: Vec<Relationship>,
    /// The metrics, in declaration order.
    pub metrics: Vec<Metric>,
    /// The model's roles.
    pub roles: Vec<String>,
    /// The model's attributes.
    pub attributes: Vec<Attribute>,
    /// The security context.
    pub context: SecurityContext,
    /// The query.
    pub query: Query,
}

impl InputSet {
    /// The dataset named `name`.
    #[must_use]
    pub fn dataset(&self, name: &str) -> Option<&Dataset> {
        self.datasets.iter().find(|dataset| dataset.name == name)
    }

    /// The same input set without any row policy: the model T6 compiles on the reduced
    /// database.
    #[must_use]
    pub fn without_policies(&self) -> Self {
        let mut copy = self.clone();
        for dataset in &mut copy.datasets {
            dataset.policies.clear();
        }
        copy
    }
}

impl Dataset {
    /// The position of the field named `name`.
    #[must_use]
    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|field| field.name == name)
    }
}

impl SecurityContext {
    /// The value of the attribute named `name`.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&AttributeValue> {
        self.attributes
            .iter()
            .find(|(attribute, _)| attribute == name)
            .map(|(_, value)| value)
    }
}
