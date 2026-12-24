//! The step of a `RelationJoin` node of a SQL-form query with a join (SQJ-8.1, SQJ-8.2): the
//! columns of both inputs, joined with the join of its kind on its `ON` condition, whose values
//! written in the query are bound parameters (E6-4.11). For a dialect that joins only on
//! equalities (E6-7), an inner join whose condition it cannot use as a join condition is a
//! cross join followed by a filter, which gives the same rows.

use std::collections::BTreeSet;

use menura_model::expression::{BinaryOperator, Expression};
use menura_representations::logical_plan::{Operation, OutputSchema, PlanNode, SchemaColumn};
use menura_representations::query_tree::RelationJoinKind;

use crate::body::{SelectBody, text_items};
use crate::error::{GenerateError, InvariantViolation};
use crate::expression::Columns;
use crate::identifiers::quote;
use crate::steps::{EMPTY_STEP_ITEM, StepWriter, error};
use crate::walk::subexpressions;

impl<'input> StepWriter<'input> {
    /// The steps of the inputs of the `RelationJoin` `node`, then the step that selects every
    /// column of `node` that later nodes read (E6-4.14) from them, joined with the join of its
    /// kind on its condition.
    pub(crate) fn relation_join(
        &mut self,
        node: &'input PlanNode,
    ) -> Result<SelectBody, GenerateError> {
        let Operation::RelationJoin {
            left,
            right,
            kind,
            condition,
            right_prefix,
            ..
        } = node.operation()
        else {
            return Err(error(InvariantViolation::NodeOutsideSlice, node));
        };
        let left_step = self.write_once(left)?;
        self.column_prefix = Some(right_prefix);
        let right_step = self.write_once(right);
        self.column_prefix = None;
        let right_step = right_step?;
        self.parameters.start_node(node.origin());
        let items = self.carried_items(node, left, right)?;
        let clauses = match (kind, condition) {
            (RelationJoinKind::Cross, None) => vec![format!("CROSS JOIN {}", right_step.name)],
            (RelationJoinKind::Inner, Some(condition))
                if !self.dialect().joins_on_any_condition()
                    && !is_join_condition(condition, left.schema(), right.schema()) =>
            {
                let condition = self.condition(node, condition)?;
                vec![
                    format!("CROSS JOIN {}", right_step.name),
                    format!("WHERE {condition}"),
                ]
            }
            (kind, Some(condition)) => {
                let condition = self.condition(node, condition)?;
                vec![format!(
                    "{} {} ON {condition}",
                    keyword(*kind),
                    right_step.name
                )]
            }
            (_, None) => return Err(error(InvariantViolation::JoinWithoutKeys, node)),
        };
        Ok(SelectBody {
            items: text_items(items),
            from: left_step.name,
            clauses,
        })
    }

    /// The items of the step of `node`, each column its step carries (E6-4.14), or the empty
    /// item when it carries none.
    fn carried_items(
        &self,
        node: &PlanNode,
        left: &PlanNode,
        right: &PlanNode,
    ) -> Result<Vec<String>, GenerateError> {
        let mut items = node
            .schema()
            .columns()
            .iter()
            .filter(|column| self.carried.carries(node, &column.name))
            .map(|column| joined_item(node, left.schema(), right.schema(), column))
            .collect::<Result<Vec<_>, _>>()?;
        if items.is_empty() {
            items.push(EMPTY_STEP_ITEM.to_owned());
        }
        Ok(items)
    }

    /// The `ON` condition of `node` over the columns of its output, which are those of its two
    /// inputs, each named once.
    fn condition(
        &mut self,
        node: &'input PlanNode,
        condition: &Expression,
    ) -> Result<String, GenerateError> {
        let mut writer = self.writer(node, Columns::Input(node.schema()));
        writer.write(condition)
    }
}

/// Whether `condition`, between inputs whose columns are `left` and `right`, is a condition
/// a dialect that joins only on equalities joins on (SQJ-8.2): a conjunction, one conjunct included, with at least one
/// top-level conjunct `x = y` in which one side reads only columns of `left` and the other only
/// columns of `right`, every other top-level conjunct reading columns of one of the two only.
#[must_use]
pub fn is_join_condition(
    condition: &Expression,
    left: &OutputSchema,
    right: &OutputSchema,
) -> bool {
    let sides = Sides { left, right };
    let conjuncts = conjuncts(condition);
    let mut equated = false;
    for conjunct in conjuncts {
        if sides.equates(conjunct) {
            equated = true;
        } else if sides.reads_both(conjunct) {
            return false;
        }
    }
    equated
}

/// The columns of the two inputs of a join.
struct Sides<'input> {
    left: &'input OutputSchema,
    right: &'input OutputSchema,
}

impl Sides<'_> {
    /// Whether `conjunct` is `x = y` with one side over the left columns only and the other over
    /// the right columns only, each reading at least one column.
    fn equates(&self, conjunct: &Expression) -> bool {
        let Expression::Binary {
            operator: BinaryOperator::Equal,
            left,
            right,
        } = conjunct
        else {
            return false;
        };
        let (first, second) = (self.side(left), self.side(right));
        matches!(
            (first, second),
            (Some(Side::Left), Some(Side::Right)) | (Some(Side::Right), Some(Side::Left))
        )
    }

    /// Whether `conjunct` reads columns of both inputs.
    fn reads_both(&self, conjunct: &Expression) -> bool {
        self.side(conjunct) == Some(Side::Both)
    }

    /// Which input the columns `expression` reads belong to; `None` when it reads none.
    fn side(&self, expression: &Expression) -> Option<Side> {
        let read = columns_read(expression);
        let in_left = read.iter().any(|name| has(self.left, name));
        let in_right = read.iter().any(|name| has(self.right, name));
        match (in_left, in_right) {
            (true, true) => Some(Side::Both),
            (true, false) => Some(Side::Left),
            (false, true) => Some(Side::Right),
            (false, false) => None,
        }
    }
}

/// The input a part of a condition reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Both,
}

/// The top-level `AND` conjuncts of `condition`, in written order.
fn conjuncts(condition: &Expression) -> Vec<&Expression> {
    match condition {
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
        } => {
            let mut found = conjuncts(left);
            found.extend(conjuncts(right));
            found
        }
        _ => vec![condition],
    }
}

/// The names of the columns `expression` reads.
fn columns_read(expression: &Expression) -> BTreeSet<&str> {
    subexpressions(expression)
        .into_iter()
        .filter_map(|node| match node {
            Expression::Reference(reference) => Some(reference.name.text()),
            _ => None,
        })
        .collect()
}

/// Whether `schema` has the column `name`.
fn has(schema: &OutputSchema, name: &str) -> bool {
    schema
        .columns()
        .iter()
        .any(|column| column.name.as_str() == name)
}

/// The SQL keyword of a join of `kind` with a condition.
fn keyword(kind: RelationJoinKind) -> &'static str {
    match kind {
        RelationJoinKind::Inner | RelationJoinKind::Cross => "INNER JOIN",
        RelationJoinKind::Left => "LEFT JOIN",
        RelationJoinKind::Right => "RIGHT JOIN",
        RelationJoinKind::Full => "FULL JOIN",
    }
}

/// The select item of the column `column`: the column of the same name of exactly one input.
fn joined_item(
    node: &PlanNode,
    left: &OutputSchema,
    right: &OutputSchema,
    column: &SchemaColumn,
) -> Result<String, GenerateError> {
    let in_left = has(left, column.name.as_str());
    let in_right = has(right, column.name.as_str());
    match (in_left, in_right) {
        (true, false) | (false, true) => Ok(quote(column.name.as_str())),
        (true, true) => Err(error(InvariantViolation::AmbiguousColumn, node)),
        (false, false) => Err(error(InvariantViolation::UnknownColumn, node)),
    }
}
