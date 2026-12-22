//! The relationships a plan column derives from (PLN-4.4), shared between the columns of a
//! join chain rather than copied at each `Join`.

use std::collections::BTreeSet;
use std::sync::Arc;

use menura_model::internal_model::NormalizedName;

/// The relationships of the `Join` nodes that bring a field a column reads to a home dataset.
///
/// A column joined along a relationship derives from it and from every relationship its left
/// keys derive from. Those are kept as a link to the set of the keys, not copied, so that the
/// lineage of a chain of n joins takes O(n), not O(n²): the names are listed once, when the
/// lineage of an output is written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Relationships {
    /// Links to the joins the column comes through.
    joins: Vec<Arc<JoinedThrough>>,
}

/// One `Join` a column comes through: its relationship, and the relationships of its left keys.
#[derive(Debug, PartialEq, Eq)]
struct JoinedThrough {
    /// The relationship of the `Join`.
    relationship: NormalizedName,
    /// The relationships its left keys derive from.
    keys: Relationships,
}

impl Relationships {
    /// The relationships of a column that `relationship` joins, with left keys that derive
    /// from `keys`.
    pub(super) fn joined(relationship: &NormalizedName, keys: &Relationships) -> Self {
        Self {
            joins: vec![Arc::new(JoinedThrough {
                relationship: relationship.clone(),
                keys: keys.clone(),
            })],
        }
    }

    /// Adds the relationships of `other`.
    pub(super) fn absorb(&mut self, other: &Relationships) {
        for join in &other.joins {
            if !self.joins.iter().any(|known| Arc::ptr_eq(known, join)) {
                self.joins.push(Arc::clone(join));
            }
        }
    }

    /// The names of the relationships, each listed once, every shared link followed once.
    pub(super) fn names(&self) -> BTreeSet<NormalizedName> {
        let mut names = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending: Vec<&Arc<JoinedThrough>> = self.joins.iter().collect();
        while let Some(join) = pending.pop() {
            if !visited.insert(Arc::as_ptr(join).addr()) {
                continue;
            }
            names.insert(join.relationship.clone());
            pending.extend(&join.keys.joins);
        }
        names
    }
}
