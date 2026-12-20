//! The lineage of the `Join` and `SemiJoin` nodes of a logical plan (PLN-4.4, PLN-4.5,
//! VAL-2.24).

use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{JoinCondition, TemporalCoverage};

use crate::lineage::provenance::{NodeLineage, Provenance};

/// `Join(left, right, relationship)`: the columns of both inputs; each column of `right` also
/// derives from `relationship` and from the relationships that bring the `left` columns of
/// `on` (PLN-4.4), and, along a temporal relationship, from the `from_time`, `valid_from` and
/// `valid_to` fields of its coverage condition (VAL-2.24). The conditions are read in every
/// branch (PLN-4.5).
pub(super) fn join(
    mut left: NodeLineage,
    mut right: NodeLineage,
    relationship: &NormalizedName,
    on: &[JoinCondition],
    temporal: Option<&TemporalCoverage>,
) -> NodeLineage {
    let mut left_keys = left.provenance_of(on.iter().map(|pair| pair.left.as_str()));
    let mut right_keys = right.provenance_of(on.iter().map(|pair| pair.right.as_str()));
    let mut coverage = Provenance::default();
    if let Some(temporal) = temporal {
        let time = left.provenance_of([temporal.from_time.as_str()]);
        let range = right.provenance_of(range_columns(temporal));
        left_keys.absorb(&time);
        right_keys.absorb(&range);
        coverage.absorb(&time);
        coverage.absorb(&range);
    }
    for provenance in right.columns.values_mut() {
        provenance.relationships.insert(relationship.clone());
        provenance
            .relationships
            .extend(left_keys.relationships.iter().cloned());
        provenance.fields.extend(coverage.fields.iter().cloned());
    }
    left.read_in_every_branch(&left_keys);
    left.read_in_every_branch(&right_keys);
    let columns = std::mem::take(&mut right.columns);
    left.columns.extend(columns);
    left.absorb_reads(right);
    left
}

/// `RelationJoin` of a SQL-form query with a join: the columns of both inputs. Every join can
/// remove or pad the rows of every branch, so every column of both sides also derives from the
/// relationships it follows (SQJ-6.2, PLN-4.4); the columns its `ON` condition reads, `read`,
/// are read in every branch (PLN-4.5).
pub(super) fn relation_join(
    mut left: NodeLineage,
    mut right: NodeLineage,
    followed: Vec<NormalizedName>,
    read: Vec<&str>,
) -> NodeLineage {
    let mut condition = left.provenance_of(read.iter().copied());
    condition.absorb(&right.provenance_of(read.iter().copied()));
    for provenance in left.columns.values_mut().chain(right.columns.values_mut()) {
        provenance.relationships.extend(followed.iter().cloned());
    }
    left.read_in_every_branch(&condition);
    let columns = std::mem::take(&mut right.columns);
    left.columns.extend(columns);
    left.absorb_reads(right);
    left
}

/// `SemiJoin`: the columns of `input`; the keys of `on` on both sides, the columns of the
/// coverage condition of a temporal relationship, and everything the plans of the related rows
/// read, are read in every branch (PLN-4.5).
pub(super) fn semi_join(
    mut input: NodeLineage,
    all: NodeLineage,
    visible: NodeLineage,
    on: &[JoinCondition],
    temporal: Option<&TemporalCoverage>,
) -> NodeLineage {
    let mut input_keys = input.provenance_of(on.iter().map(|pair| pair.left.as_str()));
    if let Some(temporal) = temporal {
        input_keys.absorb(&input.provenance_of([temporal.from_time.as_str()]));
    }
    input.read_in_every_branch(&input_keys);
    for related in [all, visible] {
        let mut related_keys = related.provenance_of(on.iter().map(|pair| pair.right.as_str()));
        if let Some(temporal) = temporal {
            related_keys.absorb(&related.provenance_of(range_columns(temporal)));
        }
        input.read_in_every_branch(&related_keys);
        input.absorb_reads(related);
    }
    input
}

/// The `valid_from` and `valid_to` columns of the coverage condition `temporal`.
fn range_columns(temporal: &TemporalCoverage) -> [&str; 2] {
    [
        temporal.range.valid_from.as_str(),
        temporal.range.valid_to.as_str(),
    ]
}
