//! The schema each operation defines for its node (E4-3 table): the check that a node's
//! columns are those its operation derives from its inputs and items.

use std::fmt;

use super::operation::Operation;
use super::schema::{OutputSchema, SchemaColumn};
use super::{PlanNode, StitchColumn};
use crate::names::{ColumnName, ColumnPrefix};
use crate::origin::Origin;

/// How a node's schema breaks the schema its operation defines (E4-3). Each one is a defect
/// of the stage that built the node, never a query error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanShapeError {
    /// A node that keeps the columns of its input has other columns (E4-3: `Filter`,
    /// `ShiftedFilter`, `SemiJoin`, `RowPolicy`, `Deduplicate`, `PeriodRange`, `Distinct`,
    /// `Sort`, `Limit`).
    InputColumnsChanged,
    /// A join's columns are not columns of its left input then of its right input, in order.
    JoinColumnsOutOfInputs,
    /// The column names are not the names the operation's items give, in order: the
    /// expressions of a `Project`; the keys then the components of an `Aggregate`; the keys then
    /// the columns of a `Stitch`; the result columns then the attached columns of a `Lookup`;
    /// the input columns then the added columns of a `Rank`, `WindowFunctions`, `ToDate` or
    /// `Window`.
    ItemNamesMismatch,
    /// A `Stitch` column names a branch the node does not have (E4-3.7).
    UnknownBranch,
    /// A `Concatenate` with fewer than two inputs (E4-3.18).
    TooFewInputs,
    /// The inputs of a `Concatenate` or a `SetOperation`, or its schema, do not have the same
    /// column names (E4-3.18, E4-3.19).
    InputNamesDiffer,
    /// A `Periods` node without exactly one column (E4-3.14).
    PeriodsWidth,
}

impl fmt::Display for PlanShapeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InputColumnsChanged => "a node that keeps its input's columns has others",
            Self::JoinColumnsOutOfInputs => "a join's columns are not those of its inputs",
            Self::ItemNamesMismatch => "a node's columns are not those its items name",
            Self::UnknownBranch => "a `Stitch` column names a branch the node does not have",
            Self::TooFewInputs => "a `Concatenate` has fewer than two inputs",
            Self::InputNamesDiffer => "the inputs of a set node have different columns",
            Self::PeriodsWidth => "a `Periods` node has not exactly one column",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for PlanShapeError {}

/// A node that [`PlanNode::new`] refused: how its schema breaks its operation's, and the origin
/// it was given, so that the caller can locate the error without keeping a copy of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedNode {
    /// How the schema breaks the schema the operation defines.
    pub error: PlanShapeError,
    /// The origin the node was given.
    pub origin: Origin,
}

impl fmt::Display for MalformedNode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(formatter)
    }
}

impl std::error::Error for MalformedNode {}

/// The schema of the input of `operation` when it outputs the columns of its input unchanged
/// (E4-3: `Filter`, `ShiftedFilter`, `SemiJoin`, `RowPolicy`, `Deduplicate`, `PeriodRange`,
/// `Distinct`, `Sort`, `Limit`); `None` for any other operation.
pub(super) fn input_schema(operation: &Operation) -> Option<&OutputSchema> {
    match operation {
        Operation::Filter { input, .. }
        | Operation::ShiftedFilter { input, .. }
        | Operation::Deduplicate { input, .. }
        | Operation::PeriodRange { input, .. }
        | Operation::Distinct { input }
        | Operation::Sort { input, .. }
        | Operation::Limit { input, .. } => Some(input.schema()),
        Operation::SemiJoin(semi_join) => Some(semi_join.input().schema()),
        Operation::RowPolicy(row_policy) => Some(row_policy.input().schema()),
        _ => None,
    }
}

/// Checks that `schema` is the schema `operation` defines (E4-3).
///
/// # Errors
///
/// The first [`PlanShapeError`] the schema breaks.
pub(super) fn check(operation: &Operation, schema: &OutputSchema) -> Result<(), PlanShapeError> {
    let columns = schema.columns();
    if let Some(input) = input_schema(operation) {
        return require(
            input.is_shared_with(schema) || input.columns() == columns,
            PlanShapeError::InputColumnsChanged,
        );
    }
    match operation {
        Operation::Join { left, right, .. } | Operation::RelationJoin { left, right, .. } => {
            require(
                is_subsequence(columns, left, right, None),
                PlanShapeError::JoinColumnsOutOfInputs,
            )
        }
        Operation::FullJoin {
            left,
            right,
            right_prefix,
            ..
        } => require(
            is_subsequence(columns, left, right, Some(right_prefix)),
            PlanShapeError::JoinColumnsOutOfInputs,
        ),
        Operation::Concatenate { inputs } => {
            require(inputs.len() >= 2, PlanShapeError::TooFewInputs)?;
            same_names(columns, inputs.iter())
        }
        Operation::SetOperation { left, right, .. } => {
            same_names(columns, [left.as_ref(), right.as_ref()].into_iter())
        }
        Operation::Periods { .. } => require(columns.len() == 1, PlanShapeError::PeriodsWidth),
        _ => named_items(operation, columns),
    }
}

/// Checks that `columns` are those the items of `operation` name, for the operations whose
/// columns follow their items (see [`PlanShapeError::ItemNamesMismatch`]); `Ok` for any other.
fn named_items(operation: &Operation, columns: &[SchemaColumn]) -> Result<(), PlanShapeError> {
    match operation {
        Operation::Project { expressions, .. } => {
            items(columns, &[], expressions.iter().map(|item| &item.name))
        }
        Operation::Aggregate {
            keys, components, ..
        } => items(
            columns,
            &[],
            keys.iter()
                .map(|key| &key.name)
                .chain(components.iter().map(|component| &component.name)),
        ),
        Operation::Stitch {
            branches,
            keys,
            columns: stitched,
        } => stitch(columns, branches, keys, stitched),
        Operation::Lookup {
            result,
            columns: attached,
            ..
        } => items(
            columns,
            &[result],
            attached.iter().map(|column| &column.name),
        ),
        Operation::Rank { input, rankings } => items(
            columns,
            &[input],
            rankings.iter().map(|column| &column.name),
        ),
        Operation::WindowFunctions { input, functions } => items(
            columns,
            &[input],
            functions.iter().map(|column| &column.name),
        ),
        Operation::ToDate { input, period, .. } | Operation::Window { input, period, .. } => {
            items(columns, &[input], std::iter::once(period))
        }
        _ => Ok(()),
    }
}

/// `Ok` when `holds`, `error` otherwise.
fn require(holds: bool, error: PlanShapeError) -> Result<(), PlanShapeError> {
    if holds { Ok(()) } else { Err(error) }
}

/// Whether `columns` are columns of `left`, then of `right`, by name, in order: a join keeps
/// some of the columns of its left input, then some of its right input, each under `prefix`
/// when the join gives one (E6-4.12).
fn is_subsequence(
    columns: &[SchemaColumn],
    left: &PlanNode,
    right: &PlanNode,
    prefix: Option<&ColumnPrefix>,
) -> bool {
    let mut available = left
        .schema()
        .columns()
        .iter()
        .map(|column| (None, column))
        .chain(
            right
                .schema()
                .columns()
                .iter()
                .map(|column| (prefix, column)),
        );
    columns.iter().all(|column| {
        available.any(|(prefix, input)| match prefix {
            Some(prefix) => prefix.field(column.name.as_str()) == Some(input.name.as_str()),
            None => column.name == input.name,
        })
    })
}

/// Checks that the names of `columns` are the columns of `inputs`, then `added`, in order.
fn items<'item>(
    columns: &[SchemaColumn],
    inputs: &[&PlanNode],
    added: impl Iterator<Item = &'item ColumnName>,
) -> Result<(), PlanShapeError> {
    let mut actual = columns.iter().map(|column| column.name.as_str());
    let inherited = inputs
        .iter()
        .flat_map(|input| input.schema().columns())
        .all(|column| actual.next() == Some(column.name.as_str()));
    require(
        inherited && added.map(ColumnName::as_str).eq(actual),
        PlanShapeError::ItemNamesMismatch,
    )
}

/// Checks the columns of a `Stitch`: its keys then its columns, each column of a branch it has.
fn stitch(
    columns: &[SchemaColumn],
    branches: &[PlanNode],
    keys: &[ColumnName],
    stitched: &[StitchColumn],
) -> Result<(), PlanShapeError> {
    require(
        stitched.iter().all(|column| column.branch < branches.len()),
        PlanShapeError::UnknownBranch,
    )?;
    items(
        columns,
        &[],
        keys.iter()
            .chain(stitched.iter().map(|column| &column.name)),
    )
}

/// Checks that `columns` and every input have the same column names, in order.
fn same_names<'node>(
    columns: &[SchemaColumn],
    mut inputs: impl Iterator<Item = &'node PlanNode>,
) -> Result<(), PlanShapeError> {
    let names = |columns: &'node [SchemaColumn]| columns.iter().map(|column| &column.name);
    require(
        inputs.all(|input| {
            names(input.schema().columns()).eq(columns.iter().map(|column| &column.name))
        }),
        PlanShapeError::InputNamesDiffer,
    )
}

/// The schema of `node` over the inputs of `operation`, an operation of the same kind with new
/// inputs: the input's schema for a node that keeps it; the input's columns, then the columns
/// `node` adds, for a node that adds columns to its input's; the schema of `node` otherwise.
pub(super) fn rederived(node: &PlanNode, operation: &Operation) -> OutputSchema {
    if let Some(input) = input_schema(operation) {
        return input.clone();
    }
    let (input, added) = match operation {
        Operation::ToDate { input, .. } | Operation::Window { input, .. } => (input, 1),
        Operation::Rank { input, rankings } => (input, rankings.len()),
        Operation::WindowFunctions { input, functions } => (input, functions.len()),
        Operation::Lookup {
            result, columns, ..
        } => (result, columns.len()),
        _ => return node.schema().clone(),
    };
    let own = node.schema().columns();
    let Some(kept) = own
        .len()
        .checked_sub(added)
        .and_then(|start| own.get(start..))
    else {
        return node.schema().clone();
    };
    let mut columns = input.schema().columns().to_vec();
    columns.extend_from_slice(kept);
    OutputSchema::new(columns)
}
