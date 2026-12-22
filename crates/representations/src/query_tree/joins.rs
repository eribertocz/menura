//! SQL form: the joins of the `FROM` clause, as written (SQJ-2).

use menura_model::expression::Expression;

use super::elements::QueryRelation;
use crate::origin::QueryLocation;

/// The kind of a join of the SQL form (SQJ-2.1, SQJ-5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelationJoinKind {
    /// `JOIN` or `INNER JOIN`.
    Inner,
    /// `LEFT [OUTER] JOIN`: it pads the relation it names (SQJ-4.6).
    Left,
    /// `RIGHT [OUTER] JOIN`: it pads every relation before it.
    Right,
    /// `FULL [OUTER] JOIN`: it pads both sides.
    Full,
    /// `CROSS JOIN`: every row with every row, without `ON`.
    Cross,
}

impl RelationJoinKind {
    /// The join kind as the explanation names it (SQJ-6.1), such as `left join`.
    ///
    /// ```
    /// use menura_representations::query_tree::RelationJoinKind;
    /// assert_eq!(RelationJoinKind::Full.name(), "full join");
    /// ```
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Inner => "inner join",
            Self::Left => "left join",
            Self::Right => "right join",
            Self::Full => "full join",
            Self::Cross => "cross join",
        }
    }

    /// Whether the join pads the relation it names (SQJ-4.6).
    #[must_use]
    pub fn pads_joined(self) -> bool {
        matches!(self, Self::Left | Self::Full)
    }

    /// Whether the join pads every relation before it (SQJ-4.6).
    #[must_use]
    pub fn pads_earlier(self) -> bool {
        matches!(self, Self::Right | Self::Full)
    }
}

/// An `ON` condition, as written (SQJ-2.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryJoinCondition {
    /// The parsed condition.
    pub expression: Expression,
    /// Where it is written.
    pub origin: QueryLocation,
    /// Where each located literal (E0F-3.1, E0F-12.4) of the condition is written, in written order (E0F-3.1).
    pub literal_origins: Vec<QueryLocation>,
}

/// One join of the `FROM` clause, after the first relation (SQJ-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryJoin {
    /// Its kind.
    pub kind: RelationJoinKind,
    /// The relation it names.
    pub relation: QueryRelation,
    /// Its `ON` condition; `None` for `CROSS JOIN`.
    pub condition: Option<QueryJoinCondition>,
}

/// Whether the relation at each position of a `FROM` clause whose joins have `kinds`, in text
/// order, is paddable (SQJ-4.6): padded by at least one join. The result has one more entry
/// than `kinds`, the first for the first relation.
///
/// ```
/// use menura_representations::query_tree::{RelationJoinKind, paddable};
/// let kinds = [RelationJoinKind::Inner, RelationJoinKind::Right, RelationJoinKind::Left];
/// assert_eq!(paddable(&kinds), vec![true, true, false, true]);
/// ```
#[must_use]
pub fn paddable(kinds: &[RelationJoinKind]) -> Vec<bool> {
    let mut padded = vec![false; kinds.len() + 1];
    for (index, kind) in kinds.iter().enumerate() {
        if kind.pads_earlier() {
            for earlier in padded.iter_mut().take(index + 1) {
                *earlier = true;
            }
        }
        if kind.pads_joined()
            && let Some(joined) = padded.get_mut(index + 1)
        {
            *joined = true;
        }
    }
    padded
}
