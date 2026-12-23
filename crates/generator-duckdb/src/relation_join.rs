//! The step of a `RelationJoin` node of a SQL-form query with a join (SQJ-8.1): the columns of
//! both inputs, joined with the join of its kind on its `ON` condition, whose values written in
//! the query are bound parameters (E6-4.11).

use menura_model::expression::Expression;
use menura_representations::logical_plan::{Operation, OutputSchema, PlanNode, SchemaColumn};
use menura_representations::query_tree::RelationJoinKind;

use crate::body::SelectBody;
use crate::error::{GenerateError, InvariantViolation};
use crate::expression::Columns;
use crate::identifiers::quote;
use crate::steps::{EMPTY_STEP_ITEM, StepWriter, error};

impl<'input> StepWriter<'input> {
    /// The steps of the inputs of the `RelationJoin` `node`, then the step that selects every
    /// column of `node` that later nodes read (E6-4.14) from them, joined with the join of its kind and on its condition.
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
        let clause = match (kind, condition) {
            (RelationJoinKind::Cross, None) => format!("CROSS JOIN {}", right_step.name),
            (kind, Some(condition)) => {
                let condition = self.condition(node, condition)?;
                format!("{} {} ON {condition}", keyword(*kind), right_step.name)
            }
            (_, None) => return Err(error(InvariantViolation::JoinWithoutKeys, node)),
        };
        Ok(SelectBody {
            items,
            from: left_step.name,
            clauses: vec![clause],
        })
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
    let has = |schema: &OutputSchema| {
        schema
            .columns()
            .iter()
            .any(|candidate| candidate.name == column.name)
    };
    match (has(left), has(right)) {
        (true, false) | (false, true) => Ok(quote(column.name.as_str())),
        (true, true) => Err(error(InvariantViolation::AmbiguousColumn, node)),
        (false, false) => Err(error(InvariantViolation::UnknownColumn, node)),
    }
}
