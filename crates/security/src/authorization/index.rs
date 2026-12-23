//! What authorization needs from a model, whoever the user is: computed once per model, so
//! that each compilation decides only the objects its query uses (R12, R13).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use menura_model::internal_model::{InternalModel, NormalizedName};
use menura_representations::bound_query::{MetricPath, SubgraphIndex};

use super::reads::{ModelReads, ReadItem, model_reads};
use super::subgraph_rules::subgraph_index;
use crate::restrictions::{Restrictions, restrictions};

/// The restriction of every field, source column and metric of a model (SCY-3.1, SCY-3.1a,
/// SCY-5.1.8), the datasets and input metrics each metric reads (E2-4.1, E2-4.3), and the
/// rule of each dataset and relationship of the authorized subgraph (E2-4.2, E2-4.8).
///
/// It depends on the model alone, never on the user, so it is built once per model and read
/// by every [`super::Authorization`] of that model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizationIndex {
    /// The roles each restricted field, source column and metric is restricted to.
    pub(super) restrictions: Restrictions<ReadItem, MetricPath>,
    /// The datasets each metric reads itself, without those of its input metrics.
    pub(super) metric_datasets: BTreeMap<MetricPath, BTreeSet<NormalizedName>>,
    /// The input metrics of each metric.
    pub(super) metric_inputs: BTreeMap<MetricPath, BTreeSet<MetricPath>>,
    /// The rule of each dataset and relationship of the authorized subgraph, and the edges of
    /// the relationship graph indexed, shared by the subgraph of every user (E2-4.8).
    pub(super) subgraph: Arc<SubgraphIndex>,
}

impl AuthorizationIndex {
    /// The index of `model`.
    #[must_use]
    pub fn new(model: &InternalModel) -> Self {
        let ModelReads {
            restriction_input,
            metric_datasets,
        } = model_reads(model);
        let restrictions = restrictions(&restriction_input);
        Self {
            subgraph: Arc::new(subgraph_index(model, &restrictions)),
            restrictions,
            metric_datasets,
            metric_inputs: restriction_input.metric_inputs,
        }
    }
}
