//! What E4 reads from a model whatever the query, indexed once per model when it is loaded,
//! so that planning a query reads only the datasets and relationships it uses (R12, R13).

use menura_model::internal_model::InternalModel;

use crate::followed::PolicyIndex;
use crate::layout::RelationshipKeys;

/// The per-model index of E4: the usable relationship graph that row policies follow
/// (E4-6.5), and the relationship key columns of each dataset (E0D-3.1). Built by
/// [`PlanIndex::new`] once per model and shared by every plan over it.
///
/// ```
/// use menura_e4_plan::PlanIndex;
/// # fn index(model: &menura_model::internal_model::InternalModel) {
/// let index = PlanIndex::new(model);
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanIndex {
    policies: PolicyIndex,
    keys: RelationshipKeys,
}

impl PlanIndex {
    /// The index of `model`: linear in its datasets, relationships and edges, up to the
    /// logarithm of an ordered map.
    #[must_use]
    pub fn new(model: &InternalModel) -> Self {
        Self {
            policies: PolicyIndex::new(model),
            keys: RelationshipKeys::of(model),
        }
    }

    /// The usable relationship graph that row policies follow.
    pub(crate) fn policies(&self) -> &PolicyIndex {
        &self.policies
    }

    /// The relationship key columns of each dataset.
    pub(crate) fn keys(&self) -> &RelationshipKeys {
        &self.keys
    }
}
