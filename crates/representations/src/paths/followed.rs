//! SQL form: the relationships each join of `FROM` follows (SQJ-4.2).

use menura_model::internal_model::NormalizedName;

/// A relationship a join follows (SQJ-4.2): for each of its column pairs, a top-level `AND`
/// conjunct of the `ON` condition equates the column of its `from` dataset on one relation with
/// the paired column of its `to` dataset on the other.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FollowedRelationship {
    /// The relationship.
    pub relationship: NormalizedName,
    /// The position in `FROM` of the earlier relation the conjuncts pair the joined relation
    /// with: a relation of the join's left input (SQJ-4.9).
    pub earlier: usize,
    /// Whether the joined relation plays the role of `from` (`a`), rather than `to` (`b`).
    pub joined_is_from: bool,
    /// Whether the join follows it toward the one side.
    pub toward_one: bool,
    /// Whether the join follows it forward: each row of the earlier relation, which is not
    /// paddable, matches at most one row of the joined relation under `key_uniqueness`
    /// evidence.
    pub forward: bool,
    /// The position in `FROM` of the joined relation: the relation of the join's right input
    /// the conjuncts pair (SQJ-4.9).
    pub joined: usize,
}

impl FollowedRelationship {
    /// The direction as the explanation states it (SQJ-6.1).
    ///
    /// ```
    /// use menura_model::internal_model::NormalizedName;
    /// use menura_representations::paths::FollowedRelationship;
    /// let followed = FollowedRelationship {
    ///     relationship: NormalizedName::new("EMP_TO_DEPT"),
    ///     earlier: 0,
    ///     joined_is_from: false,
    ///     toward_one: true,
    ///     forward: true,
    ///     joined: 1,
    /// };
    /// assert_eq!(followed.direction(), "toward the one side, forward");
    /// ```
    #[must_use]
    pub fn direction(&self) -> &'static str {
        match (self.toward_one, self.forward) {
            (true, true) => "toward the one side, forward",
            (true, false) => "toward the one side",
            (false, _) => "toward the many side",
        }
    }
}

/// What one join of `FROM` follows, in the order of the joins of the bound query: the right
/// input of the join at index i starts with the relation at position i + 1.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FollowedJoin {
    /// The relationships it follows, ordered by normalized name; possibly none.
    pub relationships: Vec<FollowedRelationship>,
}
