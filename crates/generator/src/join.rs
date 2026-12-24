//! The step of a `Join` node (E4-3.2, E6-4.12, E6-4.13): the columns of both inputs, the right
//! one matched on the key pairs.

use menura_representations::logical_plan::{
    JoinCondition, JoinKind, Operation, OutputSchema, PlanNode, SchemaColumn, TemporalCoverage,
};
use menura_representations::names::{ColumnName, ColumnPrefix};

use crate::body::{SelectBody, text_items};
use crate::coverage::{CoverageSide, coverage_conditions};
use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::join_keys::{KeySide, key_equality};
use crate::steps::{EMPTY_STEP_ITEM, StepWriter, WrittenNode, error};

/// The inputs of a `Join` node (E4-3.2).
#[derive(Debug, Clone, Copy)]
pub(crate) struct JoinInputs<'input> {
    /// The left input: the home `Scan` or the previous `Join`.
    pub(crate) left: &'input PlanNode,
    /// The right input: the `Scan` of the join instance.
    pub(crate) right: &'input PlanNode,
    /// `left` or `inner`.
    pub(crate) kind: JoinKind,
    /// The key pairs, in the order written.
    pub(crate) on: &'input [JoinCondition],
    /// Along a temporal relationship, the coverage a version must also meet (VAL-2.8).
    pub(crate) temporal: Option<&'input TemporalCoverage>,
    /// The prefix of every column of `right`.
    pub(crate) right_prefix: &'input ColumnPrefix,
}

impl<'input> JoinInputs<'input> {
    /// The inputs of `node`, when it is a `Join`.
    pub(crate) fn of(node: &'input PlanNode) -> Option<Self> {
        match node.operation() {
            Operation::Join {
                left,
                right,
                kind,
                on,
                temporal,
                right_prefix,
                ..
            } => Some(Self {
                left,
                right,
                kind: *kind,
                on,
                temporal: temporal.as_ref(),
                right_prefix,
            }),
            _ => None,
        }
    }
}

impl<'input> StepWriter<'input> {
    /// The steps of `left`, then of `right` with its columns under `right_prefix` (E6-4.12).
    fn join_sides(
        &mut self,
        left: &'input PlanNode,
        right: &'input PlanNode,
        right_prefix: &'input ColumnPrefix,
    ) -> Result<(WrittenNode, WrittenNode), GenerateError> {
        let left_step = self.write(left)?;
        self.column_prefix = Some(right_prefix);
        let right_step = self.write(right);
        self.column_prefix = None;
        Ok((left_step, right_step?))
    }

    /// The steps of `left`, then of `right` (E6-4.12), then the step that selects every column
    /// of `node` that later nodes read (E6-4.14) from them, joined on the key pairs and, along
    /// a temporal relationship, on the coverage of the row's `from_time` (VAL-2.8, VAL-2.22): a
    /// row with k covering versions gives k rows, and under `left` a row with none gives one
    /// row whose right columns are NULL. A dialect that joins only on equalities takes the
    /// steps of [`Self::temporal_join`] instead (VAL-2.23). A column of the right side of a
    /// left join is nullable (PLN-1).
    pub(crate) fn join(
        &mut self,
        node: &'input PlanNode,
        join: &JoinInputs<'input>,
    ) -> Result<SelectBody, GenerateError> {
        let JoinInputs {
            left,
            right,
            kind,
            on: keys,
            right_prefix,
            temporal,
        } = *join;
        if keys.is_empty() {
            return Err(error(InvariantViolation::JoinWithoutKeys, node));
        }
        let (left_step, right_step) = self.join_sides(left, right, right_prefix)?;
        self.parameters.start_node(node.origin());
        let dialect = self.dialect();
        if temporal.is_some() && !dialect.joins_on_any_condition() {
            return self.temporal_join(node, join, &left_step.name, &right_step.name);
        }
        let mut items = node
            .schema()
            .columns()
            .iter()
            .filter(|column| self.carried.carries(node, &column.name))
            .map(|column| joined_item(node, left.schema(), right.schema(), kind, column))
            .collect::<Result<Vec<_>, _>>()?;
        if items.is_empty() {
            items.push(EMPTY_STEP_ITEM.to_owned());
        }
        let conditions = join_conditions(dialect, node, join, &left_step.name, &right_step.name)?;
        let keyword = match kind {
            JoinKind::Left => "LEFT JOIN",
            JoinKind::Inner => "INNER JOIN",
        };
        Ok(SelectBody {
            items: text_items(items),
            from: left_step.name,
            clauses: vec![format!(
                "{keyword} {} ON {}",
                right_step.name,
                conjunction(&conditions)
            )],
        })
    }
}

/// The conditions of the `Join` `node` between the steps `left_step` and `right_step`: the
/// equality of each key pair and, along a temporal relationship, the coverage of the row's
/// `from_time` (VAL-2.8).
fn join_conditions(
    dialect: &dyn Dialect,
    node: &PlanNode,
    join: &JoinInputs<'_>,
    left_step: &str,
    right_step: &str,
) -> Result<Vec<String>, GenerateError> {
    let (left, right) = (join.left.schema(), join.right.schema());
    let mut conditions = join
        .on
        .iter()
        .map(|key| {
            let left_column = key_column(node, left, left_step, &key.left)?;
            let right_column = key_column(node, right, right_step, &key.right)?;
            key_equality(dialect, left_column.side(), right_column.side())
                .ok_or_else(|| error(InvariantViolation::IncompatibleJoinKeys, node))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(coverage) = join.temporal {
        let rows = CoverageSide {
            schema: left,
            qualifier: left_step,
        };
        let versions = CoverageSide {
            schema: right,
            qualifier: right_step,
        };
        conditions.extend(coverage_conditions(
            dialect, node, coverage, rows, versions,
        )?);
    }
    Ok(conditions)
}

/// A key column, qualified by the name of its step, with its type.
struct KeyColumn<'input> {
    sql: String,
    column: &'input SchemaColumn,
}

impl KeyColumn<'_> {
    fn side(&self) -> KeySide<'_> {
        KeySide {
            sql: &self.sql,
            logical_type: &self.column.logical_type,
        }
    }
}

/// The key column `name` of `schema`, the schema of the step `step`.
fn key_column<'input>(
    node: &PlanNode,
    schema: &'input OutputSchema,
    step: &str,
    name: &ColumnName,
) -> Result<KeyColumn<'input>, GenerateError> {
    let column = schema
        .column(name.as_str())
        .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
    Ok(KeyColumn {
        sql: format!("{step}.{}", quote(name.as_str())),
        column,
    })
}

/// The select item of the `Join` column `column`: the column of the same name of exactly one
/// input. A column of the right side of a left join must be nullable (PLN-1).
pub(crate) fn joined_item(
    node: &PlanNode,
    left: &OutputSchema,
    right: &OutputSchema,
    kind: JoinKind,
    column: &SchemaColumn,
) -> Result<String, GenerateError> {
    let has = |schema: &OutputSchema| {
        schema
            .columns()
            .iter()
            .any(|candidate| candidate.name == column.name)
    };
    match (has(left), has(right)) {
        (false, true) if kind == JoinKind::Left && !column.nullable => {
            Err(error(InvariantViolation::NonNullableJoinedColumn, node))
        }
        (true, false) | (false, true) => Ok(quote(column.name.as_str())),
        (true, true) => Err(error(InvariantViolation::AmbiguousColumn, node)),
        (false, false) => Err(error(InvariantViolation::UnknownColumn, node)),
    }
}

/// `condition`, or `(a) AND (b)` for several.
fn conjunction(conditions: &[String]) -> String {
    match conditions {
        [single] => single.clone(),
        _ => conditions
            .iter()
            .map(|condition| format!("({condition})"))
            .collect::<Vec<_>>()
            .join(" AND "),
    }
}
