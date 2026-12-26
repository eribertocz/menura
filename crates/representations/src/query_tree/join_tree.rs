//! SQL form: the join tree of `FROM` (SQJ-2.10, SQJ-2.11, SQJ-2.14) and the `USING` lists of
//! its joins (SQJ-2.9), from 1.8.0.
//!
//! The relations of `FROM` are numbered by their position in text order. Every input of a join
//! is a run of consecutive relations, so a join tree is fully described by the two ranges of
//! positions of each join's inputs.

use std::cmp::Reverse;
use std::ops::Range;

use menura_model::expression::Identifier;

use super::joins::RelationJoinKind;
use crate::origin::QueryLocation;

/// The two inputs of one join (SQJ-2.14), as ranges of positions of relations of `FROM`, in
/// text order: the *left input*, the relations combined before it within its `from_item` or
/// its parentheses, and the *right input*, the relation it names or every relation of the
/// parenthesized `from_item` it names. The right input starts where the left input ends.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JoinSides {
    /// The positions of the relations of the left input.
    pub left: Range<usize>,
    /// The positions of the relations of the right input.
    pub right: Range<usize>,
    /// Whether the join is the cross join of a comma between two items of `FROM` (SQJ-2.10).
    pub comma: bool,
}

impl JoinSides {
    /// The sides of the join at `index` of a `FROM` clause without commas or parentheses: every
    /// relation before it on the left, the one relation it names on the right.
    ///
    /// ```
    /// use menura_representations::query_tree::JoinSides;
    /// let sides = JoinSides::chain(1);
    /// assert_eq!((sides.left, sides.right), (0..2, 2..3));
    /// ```
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the index is the position of a join in a FROM clause, below its relation count, \
                  a Vec length, so adding two cannot overflow a usize"
    )]
    pub fn chain(index: usize) -> Self {
        Self {
            left: 0..index + 1,
            right: index + 1..index + 2,
            comma: false,
        }
    }

    /// Whether the right input is one relation.
    #[must_use]
    pub fn has_one_right_relation(&self) -> bool {
        self.right.len() == 1
    }

    /// The positions of the relations of both inputs, the only ones an `ON` condition may read
    /// (SQJ-2.14).
    #[must_use]
    pub fn scope(&self) -> Range<usize> {
        self.left.start..self.right.end
    }
}

/// The indexes of the joins whose sides are `sides`, in *join order* (SQJ-2.14): within a
/// `from_item`, left to right, the joins inside a parenthesized input before the join that
/// names it; then the cross joins of the commas, left to right. For a `FROM` clause without
/// commas or parentheses, join order is text order.
///
/// ```
/// use menura_representations::query_tree::{JoinSides, join_order};
/// // `a LEFT JOIN (b JOIN c ON …) ON …`: the inner join first.
/// let outer = JoinSides { left: 0..1, right: 1..3, comma: false };
/// let inner = JoinSides { left: 1..2, right: 2..3, comma: false };
/// assert_eq!(join_order(&[outer, inner]), vec![1, 0]);
/// ```
#[must_use]
pub fn join_order(sides: &[JoinSides]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..sides.len()).collect();
    order.sort_by_key(|index| {
        sides
            .get(*index)
            .map(|side| (side.comma, side.right.end, Reverse(side.left.start)))
    });
    order
}

/// Whether the relation at each position of a `FROM` clause of `relations` relations is
/// paddable (SQJ-4.6, SQJ-4.9): padded by at least one join of `joins`, given by kind and
/// sides. A `LEFT JOIN` pads every relation of its right input, a `RIGHT JOIN` every relation
/// of its left input, a `FULL JOIN` both, and inner and cross joins pad none.
///
/// ```
/// use menura_representations::query_tree::{JoinSides, RelationJoinKind, paddable_relations};
/// let left = JoinSides { left: 0..1, right: 1..3, comma: false };
/// let inner = JoinSides { left: 1..2, right: 2..3, comma: false };
/// let joins = [(RelationJoinKind::Left, &left), (RelationJoinKind::Inner, &inner)];
/// assert_eq!(paddable_relations(3, &joins), vec![false, true, true]);
/// ```
#[must_use]
pub fn paddable_relations(relations: usize, joins: &[(RelationJoinKind, &JoinSides)]) -> Vec<bool> {
    let mut padded = vec![false; relations];
    for (kind, sides) in joins {
        let mut pad = |range: &Range<usize>| {
            for position in range.clone() {
                if let Some(slot) = padded.get_mut(position) {
                    *slot = true;
                }
            }
        };
        if kind.pads_earlier() {
            pad(&sides.left);
        }
        if kind.pads_joined() {
            pad(&sides.right);
        }
    }
    padded
}

/// One name of a `USING` list, as written (SQJ-2.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryUsingName {
    /// The name.
    pub name: Identifier,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// The `USING` list of a join, as written (SQJ-2.9): its names, in written order, none written
/// twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryUsing {
    /// The names, in written order.
    pub names: Vec<QueryUsingName>,
    /// Where the `USING` keyword is written.
    pub origin: QueryLocation,
}
