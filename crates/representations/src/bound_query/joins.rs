//! SQL form: the relations and joins of a query with a join, bound to the model (SQJ-3).
//!
//! An expression of this module is in *relation form*: each field reference is qualified by
//! the normalized exposed name of the relation it reads (SQJ-2.3), as a delimited identifier,
//! and names the field by its normalized name, also delimited. Later stages read it through
//! [`BoundJoins::relation_named`].

use menura_model::expression::{Expression, Identifier, Reference};
use menura_model::internal_model::NormalizedName;

use crate::origin::QueryLocation;
use crate::query_tree::{RelationJoinKind, paddable};

/// One relation of `FROM`, bound (SQJ-3.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundRelation {
    /// Its dataset.
    pub dataset: NormalizedName,
    /// Its exposed name after the upper-case mapping of E0D-1.1 (SQJ-2.3).
    pub name: NormalizedName,
    /// Its exposed name as the query writes it, which names it in the explanation (SQJ-6.1).
    pub written: String,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// One join of `FROM`, bound: it names the relation after the relations before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundJoin {
    /// Its kind (SQJ-5.3).
    pub kind: RelationJoinKind,
    /// Its `ON` condition in relation form; `None` for `CROSS JOIN`.
    pub condition: Option<Expression>,
    /// Where its relation is written.
    pub origin: QueryLocation,
}

/// A dimension of a query with a join: the relation it reads and its expression in relation
/// form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedDimension {
    /// The position in `FROM` of the relation it reads; `None` when it reads no field.
    pub relation: Option<usize>,
    /// Its expression in relation form: a reference for a field dimension.
    pub expression: Expression,
}

/// The relations and joins of a SQL-form query with a join (SQJ-1), with the relation each
/// element reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundJoins {
    /// The relations of `FROM`, in text order: at least two.
    pub relations: Vec<BoundRelation>,
    /// The joins, in text order: the join at index i names the relation at index i + 1.
    pub joins: Vec<BoundJoin>,
    /// The dimensions, in output order.
    pub dimensions: Vec<JoinedDimension>,
    /// The `WHERE` condition in relation form, when written.
    pub filter: Option<Expression>,
    /// For each metric, in output order, the position in `FROM` of the relation of each of
    /// its `AGG(…)` terms, in written order: one for a metric that is one term.
    pub metric_relations: Vec<Vec<usize>>,
}

impl BoundJoins {
    /// The position in `FROM` of the relation whose normalized exposed name is `name`.
    #[must_use]
    pub fn relation_named(&self, name: &str) -> Option<usize> {
        self.relations
            .iter()
            .position(|relation| relation.name.as_str() == name)
    }

    /// Whether the relation at each position of `FROM` is paddable (SQJ-4.6).
    #[must_use]
    pub fn paddable(&self) -> Vec<bool> {
        let kinds: Vec<RelationJoinKind> = self.joins.iter().map(|join| join.kind).collect();
        paddable(&kinds)
    }

    /// The positions of the measured instances (SQJ-4.3), in `FROM` order, each once.
    #[must_use]
    pub fn measured(&self) -> Vec<usize> {
        let mut measured: Vec<usize> = self.metric_relations.iter().flatten().copied().collect();
        measured.sort_unstable();
        measured.dedup();
        measured
    }
}

/// The reference in relation form to the field `field` of the relation whose normalized
/// exposed name is `relation`; `None` when either name is empty.
///
/// ```
/// use menura_model::internal_model::NormalizedName;
/// use menura_representations::bound_query::relation_reference;
/// let reference = relation_reference(&NormalizedName::new("E"), &NormalizedName::new("SAL"))
///     .expect("names are not empty");
/// assert_eq!(reference.name.text(), "SAL");
/// ```
#[must_use]
pub fn relation_reference(relation: &NormalizedName, field: &NormalizedName) -> Option<Reference> {
    Some(Reference {
        qualifier: Some(Identifier::delimited(relation.as_str())?),
        name: Identifier::delimited(field.as_str())?,
    })
}
