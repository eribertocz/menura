//! The row-policy nodes (E4-6.11): `RowPolicy` (E4-3.17) and `SemiJoin` (E4-3.4).
//!
//! Their fields are private, so that a node is built only through [`RowPolicyOperation::new`]
//! and [`SemiJoinOperation::new`], which only E4 calls (E4-6.12). A later stage keeps a node as
//! E4 built it: it may only place it over a new input with `with_input`, as a rewrite that
//! changes the `Scan` below does, or, for E5-3.5a, move it onto a summary `Scan` with `mapped`.

use std::sync::Arc;

use menura_model::expression::Expression;
use menura_model::internal_model::NormalizedName;

use super::PlanNode;
use super::coverage::TemporalCoverage;
use super::items::JoinCondition;
use crate::non_empty::NonEmpty;

/// The policies of one dataset that a `RowPolicy` names, from the one computation of E4-6.13,
/// each by its name as declared, in CON-5 order of the names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PolicyNames {
    /// The applicable set (E4-6.13): what lineage and the audit record name.
    pub applicable: Vec<String>,
    /// What the `E4-6.10` explanation entries name: the applicable set, and under no grant
    /// (E4-6.4) also the role-scoped policies the user is not exempt from (E4-6.13).
    pub explained: Vec<String>,
}

/// `RowPolicy(input, dataset, policies, predicate)` (E4-3.17): keep the rows of `input` for
/// which `predicate`, the row filter `G AND R` of `dataset` for the user, is TRUE. Its output is
/// the columns of `input`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowPolicyOperation {
    input: Box<PlanNode>,
    dataset: NormalizedName,
    /// Shared, so that cloning the node, which E5 does at each rewrite, copies no name.
    policies: Arc<PolicyNames>,
    predicate: Expression,
}

impl RowPolicyOperation {
    /// The row policies of `dataset` over `input`, a `Scan` of it: `policies` names its
    /// applicable set and the policies its explanation names, and `predicate` is its row filter
    /// over the columns of `input` (E4-6.13). Built only by E4 (E4-6.12).
    #[must_use]
    pub fn new(
        input: PlanNode,
        dataset: NormalizedName,
        policies: PolicyNames,
        predicate: Expression,
    ) -> Self {
        Self {
            input: Box::new(input),
            dataset,
            policies: Arc::new(policies),
            predicate,
        }
    }

    /// The input: a `Scan` of the dataset, or of a summary of it (E5-3.5a).
    #[must_use]
    pub fn input(&self) -> &PlanNode {
        &self.input
    }

    /// The input, to be replaced in place, as [`Self::with_input`] does.
    pub fn input_mut(&mut self) -> &mut PlanNode {
        &mut self.input
    }

    /// The dataset whose policies the node applies.
    #[must_use]
    pub fn dataset(&self) -> &NormalizedName {
        &self.dataset
    }

    /// The applicable set of the dataset (E4-6.13): the names of its policies, as declared.
    #[must_use]
    pub fn policies(&self) -> &[String] {
        &self.policies.applicable
    }

    /// The names of the policies the `E4-6.10` explanation entries name (E4-6.13).
    #[must_use]
    pub fn explained(&self) -> &[String] {
        &self.policies.explained
    }

    /// The row filter `G AND R`, over the columns of the input.
    #[must_use]
    pub fn predicate(&self) -> &Expression {
        &self.predicate
    }

    /// The same node over `input`, which reads the same rows with other columns.
    #[must_use]
    pub fn with_input(&self, input: PlanNode) -> Self {
        self.mapped(input, self.predicate.clone())
    }

    /// The same node over `input`, a summary `Scan`, with `predicate`, the row filter with every
    /// base field mapped to its summary field (E5-3.5a, SUM-3.6).
    #[must_use]
    pub fn mapped(&self, input: PlanNode, predicate: Expression) -> Self {
        Self {
            input: Box::new(input),
            dataset: self.dataset.clone(),
            policies: self.policies.clone(),
            predicate,
        }
    }

    /// Whether `other` is the same node over any input: the same dataset, applicable set and
    /// predicate (E5-6.1).
    #[must_use]
    pub fn same_except_input(&self, other: &Self) -> bool {
        self.dataset == other.dataset
            && self.policies == other.policies
            && self.predicate == other.predicate
    }
}

/// `SemiJoin(input, path, predicate)` (E4-3.4): keep the rows of `input` that are visible along
/// one relationship to D' (E4-6.5a): a row is kept only if it has at least one match in
/// `related_all`, and its number of matches in `related_visible` equals its number of matches
/// in `related_all`. A NULL key never matches; along a temporal relationship, a match is a
/// version that also covers the row's `from_time` (VAL-2.17). Its output is the columns of
/// `input`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemiJoinOperation {
    input: Box<PlanNode>,
    relationship: NormalizedName,
    on: NonEmpty<JoinCondition>,
    temporal: Option<TemporalCoverage>,
    related_all: Box<PlanNode>,
    /// Shared by every reader of the same visible rows (E4-6.5c).
    related_visible: Arc<PlanNode>,
}

impl SemiJoinOperation {
    /// The rows of `input`, rows of a dataset D, visible along `relationship` from D to D':
    /// `on` pairs a column of `input` with a column of `related_all` and `related_visible`, in
    /// the order written, at least once (E4-3.4); `temporal` is the coverage along a temporal
    /// relationship; `related_all` is the unfiltered `Scan` of D', and `related_visible` the
    /// plan of V(D'), the one node that every reader of the same visible rows shares (E4-6.5c).
    /// Built only by E4 (E4-6.12).
    #[must_use]
    pub fn new(
        input: PlanNode,
        relationship: NormalizedName,
        on: NonEmpty<JoinCondition>,
        temporal: Option<TemporalCoverage>,
        related_all: PlanNode,
        related_visible: Arc<PlanNode>,
    ) -> Self {
        Self {
            input: Box::new(input),
            relationship,
            on,
            temporal,
            related_all: Box::new(related_all),
            related_visible,
        }
    }

    /// The rows of the dataset D.
    #[must_use]
    pub fn input(&self) -> &PlanNode {
        &self.input
    }

    /// The input, to be replaced in place, as [`Self::with_input`] does.
    pub fn input_mut(&mut self) -> &mut PlanNode {
        &mut self.input
    }

    /// The relationship of the step from D to D'.
    #[must_use]
    pub fn relationship(&self) -> &NormalizedName {
        &self.relationship
    }

    /// The key equalities: `left` is a column of the input, `right` the paired column of the
    /// related rows, in the order written.
    #[must_use]
    pub fn on(&self) -> &[JoinCondition] {
        &self.on
    }

    /// Along a temporal relationship, the coverage a related version must also meet: `from_time`
    /// over the input, the range over the related rows (VAL-2.8, VAL-2.17); `None` for a plain
    /// one.
    #[must_use]
    pub fn temporal(&self) -> Option<&TemporalCoverage> {
        self.temporal.as_ref()
    }

    /// The unfiltered `Scan` of D'.
    #[must_use]
    pub fn related_all(&self) -> &PlanNode {
        &self.related_all
    }

    /// The plan of the visible rows of D': its own row-policy nodes over a `Scan` of D'. The
    /// same node is shared by every reader of the same visible rows (E4-6.5c), so a walk of the
    /// plan visits it once with [`super::VisitedNodes`].
    #[must_use]
    pub fn related_visible(&self) -> &PlanNode {
        &self.related_visible
    }

    /// The same node over `input`, which reads the same rows with other columns.
    #[must_use]
    pub fn with_input(&self, input: PlanNode) -> Self {
        Self {
            input: Box::new(input),
            relationship: self.relationship.clone(),
            on: self.on.clone(),
            temporal: self.temporal.clone(),
            related_all: self.related_all.clone(),
            related_visible: self.related_visible.clone(),
        }
    }

    /// The same node over `input`, a summary `Scan`, with `on`, its key equalities with every
    /// base field mapped to its summary field (E5-3.5a, SUM-3.6); `None` along a temporal
    /// relationship, which never uses a summary (VAL-2.19).
    #[must_use]
    pub fn mapped(&self, input: PlanNode, on: NonEmpty<JoinCondition>) -> Option<Self> {
        self.temporal.is_none().then(|| Self {
            input: Box::new(input),
            relationship: self.relationship.clone(),
            on,
            temporal: None,
            related_all: self.related_all.clone(),
            related_visible: self.related_visible.clone(),
        })
    }

    /// Whether `other` is the same node over any input: the same relationship, keys, coverage
    /// and related rows (E5-6.1).
    #[must_use]
    pub fn same_except_input(&self, other: &Self) -> bool {
        self.relationship == other.relationship
            && self.on == other.on
            && self.temporal == other.temporal
            && self.related_all == other.related_all
            && self.related_visible == other.related_visible
    }
}
