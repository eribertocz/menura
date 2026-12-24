//! SQL form: the relations and joins of a query with a join, bound to the model (SQJ-3).
//!
//! An expression of this module is in *relation form*: each field reference is qualified by
//! the normalized exposed name of the relation it reads (SQJ-2.3), as a delimited identifier,
//! and names the field by its normalized name, also delimited. Later stages read it through
//! [`BoundJoins::relation_named`].

use menura_model::expression::{Expression, Identifier, Reference};
use menura_model::internal_model::NormalizedName;

use crate::origin::QueryLocation;
use crate::query_tree::{JoinSides, RelationJoinKind, join_order, paddable_relations};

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

/// One join of `FROM`, bound: it combines its left input with its right input (SQJ-2.14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundJoin {
    /// Its kind (SQJ-5.3).
    pub kind: RelationJoinKind,
    /// Its `ON` condition in relation form, the one SQJ-2.9 gives a `USING` join included;
    /// `None` for a cross join.
    pub condition: Option<Expression>,
    /// Where the first relation of its right input is written.
    pub origin: QueryLocation,
    /// Its left and right inputs (SQJ-2.14).
    pub sides: JoinSides,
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
    /// The joins, in the text order of the relations they name: the right input of the join at
    /// index i starts with the relation at index i + 1 (SQJ-2.14).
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

    /// Whether the relation at each position of `FROM` is paddable (SQJ-4.6, SQJ-4.9).
    #[must_use]
    pub fn paddable(&self) -> Vec<bool> {
        let joins: Vec<(RelationJoinKind, &JoinSides)> = self
            .joins
            .iter()
            .map(|join| (join.kind, &join.sides))
            .collect();
        paddable_relations(self.relations.len(), &joins)
    }

    /// The indexes of the joins in join order (SQJ-2.14).
    #[must_use]
    pub fn order(&self) -> Vec<usize> {
        let sides: Vec<JoinSides> = self.joins.iter().map(|join| join.sides.clone()).collect();
        join_order(&sides)
    }

    /// Whether `FROM` has a comma or a parenthesized join whose right input has more than one
    /// relation, the queries for which SQJ-7.11 restricts E5.
    #[must_use]
    pub fn is_tree(&self) -> bool {
        self.joins
            .iter()
            .any(|join| join.sides.comma || !join.sides.has_one_right_relation())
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
