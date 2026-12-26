//! The `Join` steps along the join tree of a branch (E4-4.0c) and the fields each `Scan`
//! reads.

use std::collections::{BTreeMap, BTreeSet};

use menura_contracts::types::common::LogicalType;
use menura_model::internal_model::NormalizedName;
use menura_representations::check_shapes::VersionRange;
use menura_representations::logical_plan::{
    JoinKind, Operation, OutputSchema, PlanNode, SchemaColumn, TemporalCoverage, comparison_type,
};
use menura_representations::names::ColumnName;

use crate::coverage::PlacedCoverage;
use crate::error::{InvariantViolation, PlanError};
use crate::instance_reads::InstanceReads;
use crate::layout::{Layout, PlacedInstance};
use crate::scan::instance_scan;
use crate::visibility::Visibility;

/// `left` joined with the visible rows of every join instance of `layout`, in path order, one
/// left `Join` per instance (E4-6.5c). The `Scan` of each instance reads its columns of
/// `reads`, its source columns typed by the catalog of `visibility`, and `visibility` places
/// its own `Filter` and `SemiJoin` nodes over it. A `Join` outputs the columns of its left
/// input, then those of its right input, which a home row without a match fills with NULL
/// (E4-4.1), each only while a later node reads it: a column of `above`, read by the nodes
/// over the joins, or a column a later `Join` condition reads (E6-4.14). Its output thus
/// does not grow with the number of joins below it, and planning stays linear in the number
/// of join instances (R13).
///
/// # Errors
///
/// An internal error for a field without a type, for a source column the catalog does not
/// have, or from `visibility`.
pub(crate) fn join_instances(
    left: PlanNode,
    layout: &Layout<'_>,
    reads: &InstanceReads,
    above: &BTreeSet<&str>,
    visibility: &Visibility<'_>,
) -> Result<PlanNode, PlanError> {
    let mut later = LaterReads::of(layout);
    let mut node = left;
    for (instance, read) in layout.instances().iter().zip(&reads.instances) {
        let scan = instance_scan(instance.dataset, &instance.prefix, read, visibility.catalog)?;
        let right = visibility.visible_rows(scan, instance.dataset, Some(&instance.prefix))?;
        let temporal = instance
            .temporal
            .as_ref()
            .map(|placed| coverage(placed, node.schema(), right.schema()))
            .transpose()
            .map_err(|violation| PlanError::invariant(violation, &instance.origin))?;
        later.consume(instance);
        let columns = joined_columns(&node, &right, |name| {
            above.contains(name) || later.reads(name)
        });
        let operation = Operation::Join {
            left: Box::new(node),
            right: Box::new(right),
            relationship: instance.relationship.clone(),
            kind: JoinKind::Left,
            on: instance.on.clone(),
            temporal,
            right_prefix: instance.prefix.clone(),
        };
        let schema = OutputSchema::new(columns);
        node = PlanNode::new(operation, schema, instance.origin.clone())?;
    }
    Ok(node)
}

/// The columns of a `Join` of `left` and `right` that `carried` keeps: those of `left`, then
/// those of `right`, nullable, since a home row without a match fills them with NULL (E4-4.1).
fn joined_columns(
    left: &PlanNode,
    right: &PlanNode,
    carried: impl Fn(&str) -> bool,
) -> Vec<SchemaColumn> {
    let kept = |column: &&SchemaColumn| carried(column.name.as_str());
    let mut columns: Vec<SchemaColumn> = left
        .schema()
        .columns()
        .iter()
        .filter(kept)
        .cloned()
        .collect();
    columns.extend(
        right
            .schema()
            .columns()
            .iter()
            .filter(kept)
            .cloned()
            .map(|mut column| {
                column.nullable = true;
                column
            }),
    );
    columns
}

/// The columns that the `Join` conditions of the instances not yet joined read from their
/// left input, each with the number of conditions that read it.
struct LaterReads<'layout>(BTreeMap<&'layout str, usize>);

impl<'layout> LaterReads<'layout> {
    /// The left reads of every instance of `layout`.
    fn of(layout: &'layout Layout<'_>) -> Self {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for instance in layout.instances() {
            for name in left_reads(instance) {
                let count = counts.entry(name).or_default();
                *count = count.saturating_add(1);
            }
        }
        Self(counts)
    }

    /// Removes the left reads of `instance`, which is being joined.
    fn consume(&mut self, instance: &'layout PlacedInstance<'_>) {
        for name in left_reads(instance) {
            if let Some(count) = self.0.get_mut(name) {
                *count = count.saturating_sub(1);
            }
        }
    }

    /// Whether a later `Join` condition reads the column `name`.
    fn reads(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|count| *count > 0)
    }
}

/// The columns the `Join` of `instance` reads from its left input: the left side of each key
/// equality and, along a temporal relationship, the `from_time` of its coverage (VAL-2.8).
fn left_reads<'instance>(
    instance: &'instance PlacedInstance<'_>,
) -> impl Iterator<Item = &'instance str> {
    let keys = instance.on.iter().map(|condition| condition.left.as_str());
    let time = instance
        .temporal
        .iter()
        .map(|placed| placed.from_time.as_str());
    keys.chain(time)
}

/// The coverage condition of `placed` over the left and right schemas of its `Join`
/// (VAL-2.8), its values compared as [`comparison_type`] states (VAL-2.9).
///
/// # Errors
///
/// [`InvariantViolation::ForeignField`] when a side does not have the column of its field.
pub(crate) fn coverage(
    placed: &PlacedCoverage,
    left: &OutputSchema,
    right: &OutputSchema,
) -> Result<TemporalCoverage, InvariantViolation> {
    let time = column_type(left, &placed.from_time)?;
    let start = column_type(right, &placed.valid_from)?;
    let end = column_type(right, &placed.valid_to)?;
    Ok(TemporalCoverage {
        from_time: placed.from_time.clone(),
        range: VersionRange {
            valid_from: placed.valid_from.clone(),
            valid_to: placed.valid_to.clone(),
            valid_to_bound: placed.valid_to_bound,
            open_end: placed.open_end.clone(),
        },
        compared_as: comparison_type([time, start, end]),
    })
}

/// The logical type of the column `name` of `schema`.
fn column_type<'schema>(
    schema: &'schema OutputSchema,
    name: &ColumnName,
) -> Result<&'schema LogicalType, InvariantViolation> {
    schema
        .column(name.as_str())
        .map(|column| &column.logical_type)
        .ok_or(InvariantViolation::ForeignField)
}

/// The columns the `Join` conditions of `layout` read, both sides, the coverage condition of a
/// temporal relationship included (VAL-2.8).
pub(crate) fn join_reads(layout: &Layout<'_>) -> Vec<NormalizedName> {
    let mut read = Vec::new();
    for instance in layout.instances() {
        for condition in &instance.on {
            read.push(NormalizedName::new(condition.left.as_str()));
            read.push(NormalizedName::new(condition.right.as_str()));
        }
        if let Some(placed) = &instance.temporal {
            for column in [&placed.from_time, &placed.valid_from, &placed.valid_to] {
                read.push(NormalizedName::new(column.as_str()));
            }
        }
    }
    read
}
