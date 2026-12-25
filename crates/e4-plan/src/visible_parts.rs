//! The parts of the visible rows of a dataset while E4 builds them (E4-6.5, E4-6.5c): the
//! visible rows of one dataset still being built, a `SemiJoin` waiting for the visible rows of
//! its related dataset, and the key pairs and columns a `SemiJoin` reads.

use std::sync::Arc;

use menura_model::expression::Expression;
use menura_model::internal_model::{Dataset, GraphEdge, NormalizedName, Relationship};
use menura_representations::logical_plan::{JoinCondition, PlanNode, SemiJoinOperation};
use menura_representations::names::{ColumnName, ColumnPrefix};
use menura_representations::non_empty::NonEmpty;
use menura_representations::origin::Origin;

use crate::columns::column_reference;
use crate::coverage::PlacedCoverage;
use crate::error::{InvariantViolation, PlanError};
use crate::joins::coverage;
use crate::layout::key_name;
use crate::rewrite::rewrite;

/// The pair (D, A) of E4-6.5c: a dataset and the datasets of the current chain it reaches,
/// ordered by name.
pub(crate) type SharedKey = (NormalizedName, Vec<NormalizedName>);

/// The visible rows of one dataset while they are built: the `RowPolicy` and the `SemiJoin`s
/// joined so far, and the relationships still to follow.
pub(crate) struct Building<'walk> {
    /// The dataset.
    pub(crate) dataset: &'walk Dataset,
    /// The prefix of its columns; none for the visible rows a `SemiJoin` reads.
    pub(crate) prefix: Option<&'walk ColumnPrefix>,
    /// The current chain of E4-6.5b, ending with the dataset.
    pub(crate) chain: Vec<NormalizedName>,
    /// The plan built so far.
    pub(crate) node: PlanNode,
    /// The relationships E4-6.5 follows from the dataset that are still to join.
    pub(crate) edges: std::vec::IntoIter<&'walk GraphEdge>,
}

/// A `SemiJoin` waiting for the visible rows of its related dataset (E4-6.5c).
pub(crate) struct PendingSemiJoin<'plan> {
    /// The relationship it follows.
    pub(crate) relationship: NormalizedName,
    /// The origin of the relationship.
    pub(crate) origin: Origin,
    /// The related dataset.
    pub(crate) related: &'plan Dataset,
    /// The chain of E4-6.5b once it steps on to the related dataset.
    pub(crate) related_chain: Vec<NormalizedName>,
    /// The key pairs.
    pub(crate) on: NonEmpty<JoinCondition>,
    /// The temporal coverage, placed.
    pub(crate) placed: Option<PlacedCoverage>,
    /// The unfiltered `Scan` of the related dataset.
    pub(crate) related_all: PlanNode,
    /// The pair (D, A) of the visible rows it reads.
    pub(crate) key: SharedKey,
}

impl PendingSemiJoin<'_> {
    /// The `SemiJoin` of `input` that this describes, over `related_visible`, the visible rows
    /// of the related dataset.
    ///
    /// # Errors
    ///
    /// An internal error when the temporal coverage reads a column that `input` or the
    /// unfiltered `Scan` does not have.
    pub(crate) fn semi_join(
        self,
        input: PlanNode,
        related_visible: Arc<PlanNode>,
    ) -> Result<PlanNode, PlanError> {
        let temporal = self
            .placed
            .map(|placed| coverage(&placed, input.schema(), self.related_all.schema()))
            .transpose()
            .map_err(|violation| PlanError::invariant(violation, &self.origin))?;
        Ok(PlanNode::semi_join(
            SemiJoinOperation::new(
                input,
                self.relationship,
                self.on,
                temporal,
                self.related_all,
                related_visible,
            ),
            self.origin,
        ))
    }
}

/// The columns the `Scan`s of `related`, the related dataset of a `SemiJoin` along
/// `relationship`, read: the [`key_name`] of each of its `to_columns`, then the range of
/// `placed` when it is temporal.
pub(crate) fn related_fields(
    relationship: &Relationship,
    related: &Dataset,
    placed: Option<&PlacedCoverage>,
) -> Vec<NormalizedName> {
    let mut fields: Vec<NormalizedName> = relationship
        .to_columns
        .iter()
        .map(|key| key_name(related, key))
        .collect();
    if let Some(placed) = placed {
        for column in [&placed.valid_from, &placed.valid_to] {
            fields.push(NormalizedName::new(column.as_str()));
        }
    }
    fields
}

/// The equalities of `relationship` from `dataset` to `related`: the [`key_name`] of each
/// `from_columns` key of `dataset` as a column of the input under `prefix`, with the
/// [`key_name`] of its paired `to_columns` key of `related`. A key that is a source column and
/// not a field is read under the source prefix of its dataset (E0D-3.1).
pub(crate) fn key_pairs(
    relationship: &Relationship,
    dataset: &Dataset,
    related: &Dataset,
    prefix: Option<&ColumnPrefix>,
) -> Result<NonEmpty<JoinCondition>, InvariantViolation> {
    let pairs = relationship
        .from_columns
        .iter()
        .zip(&relationship.to_columns)
        .map(|(from, to)| JoinCondition {
            left: column_of(&key_name(dataset, from), prefix),
            right: ColumnName::new(key_name(related, to).as_str()),
        })
        .collect();
    NonEmpty::new(pairs).ok_or(InvariantViolation::KeylessRelationship)
}

pub(crate) fn unknown_relationship(dataset: &Dataset) -> PlanError {
    PlanError::invariant(
        InvariantViolation::UnknownRelationship,
        &Origin::Model(dataset.location.clone()),
    )
}

/// The `Scan` column of `field` under `prefix`.
pub(crate) fn column_of(field: &NormalizedName, prefix: Option<&ColumnPrefix>) -> ColumnName {
    prefix.map_or_else(
        || ColumnName::new(field.as_str()),
        |prefix| prefix.column(field.as_str()),
    )
}

/// `predicate`, over the unprefixed `Scan` columns, with every column under `prefix`.
pub(crate) fn prefixed(
    predicate: &Expression,
    prefix: Option<&ColumnPrefix>,
) -> Result<Expression, InvariantViolation> {
    let Some(prefix) = prefix else {
        return Ok(predicate.clone());
    };
    rewrite(predicate, &mut |node| match node {
        Expression::Reference(reference) => column_reference(
            column_of(&NormalizedName::new(reference.name.text()), Some(prefix)).as_str(),
        )
        .map(Some),
        _ => Ok(None),
    })
}
