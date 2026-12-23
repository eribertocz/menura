//! E5-3.5a: the branch that reads a summary instead of its home dataset.

use std::collections::BTreeSet;

use menura_model::expression::Expression;
use menura_representations::logical_plan::{
    JoinCondition, NamedExpression, Operation, OutputSchema, PlanNode, ShiftedRange,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::Origin;

use super::branch::{BranchShape, ShiftedPart};
use super::eligibility::SummaryUse;
use super::expression_map::{column_reference, columns_read, renamed};

/// The branch `branch` reading the summary of `summary_use` (E5-3.5a): a `Scan` of the
/// summary, then the `RowPolicy` of the base's applicable row policies and its propagation
/// `SemiJoin` nodes, moved onto it (E4-6.12), its `Join` nodes, its query filter and `date_range` predicate and its
/// computed dimensions, every reference to a base field mapped to the summary field of the
/// dimension with that `base`, then the `Aggregate` of its keys, mapped, and the recomposed
/// components (SUM-3.1). The `Aggregate` keeps the output schema of the base branch, whose
/// types E6 enforces (SUM-3.8).
///
/// `None` when `branch` is not the branch `summary_use` was found eligible for: it is not an
/// `Aggregate` over the nodes of E4-4, it has a `Deduplicate` (SUM-3.2), or it reads a column
/// of its home `Scan` that no summary field maps.
pub(crate) fn summary_branch(branch: &PlanNode, summary_use: &SummaryUse) -> Option<PlanNode> {
    let shape = BranchShape::of(branch)?;
    if shape.deduplicate || shape.components.len() != summary_use.components.len() {
        return None;
    }
    let mapping = Mapping::new(summary_use, shape.scan);
    let mut node = summary_scan(summary_use);
    if let Some(policy) = shape.row_policy {
        node = mapping.row_policy(node, policy.node)?;
    }
    for semi_join in &shape.semi_joins {
        node = mapping.semi_join(node, semi_join.node)?;
    }
    for join in &shape.joins {
        node = mapping.join(node, join.node)?;
    }
    if let Some(query_filter) = shape.query_filter {
        node = filter(
            node,
            mapping.expression(query_filter.value)?,
            query_filter.node.origin(),
        );
    }
    if let Some(shifted) = shape.shifted_filter {
        node = shifted_filter(node, shifted, &mapping)?;
    }
    if shape.project.is_some() {
        node = mapping.project(node, &shape)?;
    }
    mapping.aggregate(node, &shape)
}

/// The `ShiftedFilter` of a `prior_period` branch over `input`, its predicate and the column of
/// its shifted range mapped to the summary fields; `None` when one reads an unmapped column.
fn shifted_filter(
    input: PlanNode,
    shifted: ShiftedPart<'_>,
    mapping: &Mapping<'_>,
) -> Option<PlanNode> {
    let predicate = match shifted.predicate {
        Some(predicate) => Some(mapping.expression(predicate)?),
        None => None,
    };
    let range = ShiftedRange {
        column: mapping.expression(&shifted.range.column)?,
        ..shifted.range.clone()
    };
    let schema = input.schema().clone();
    Some(PlanNode::new(
        Operation::ShiftedFilter {
            input: Box::new(input),
            predicate,
            range,
        },
        schema,
        shifted.node.origin().clone(),
    ))
}

/// The `Scan` of the summary of `summary_use`, with the columns its branch reads.
fn summary_scan(summary_use: &SummaryUse) -> PlanNode {
    PlanNode::new(
        Operation::Scan {
            dataset: summary_use.summary.clone(),
            row_identity: None,
        },
        OutputSchema::new(summary_use.columns.clone()),
        summary_use.origin.clone(),
    )
}

/// `Filter(input, predicate)`, with the schema of `input`.
fn filter(input: PlanNode, predicate: Expression, origin: &Origin) -> PlanNode {
    let schema = input.schema().clone();
    PlanNode::new(
        Operation::Filter {
            input: Box::new(input),
            predicate,
        },
        schema,
        origin.clone(),
    )
}

/// Maps the columns of the home `Scan` to the summary fields of their dimensions (E5-3.5a).
pub(crate) struct Mapping<'input> {
    summary_use: &'input SummaryUse,
    /// The columns of the home `Scan` of the base branch.
    home: Vec<ColumnName>,
}

impl<'input> Mapping<'input> {
    /// The mapping of the columns of `home_scan`, the home `Scan` of the branch, under
    /// `summary_use`.
    pub(crate) fn new(summary_use: &'input SummaryUse, home_scan: &PlanNode) -> Self {
        let home = home_scan
            .schema()
            .columns()
            .iter()
            .map(|column| column.name.clone())
            .collect();
        Self { summary_use, home }
    }

    /// The `Aggregate` of the branch over `input`: its keys mapped, the recomposed
    /// components, and the output schema of the base `Aggregate` (SUM-3.8).
    fn aggregate(&self, input: PlanNode, shape: &BranchShape<'_>) -> Option<PlanNode> {
        let keys = shape
            .keys
            .iter()
            .map(|key| {
                Some(NamedExpression {
                    expression: self.expression(&key.expression)?,
                    ..key.clone()
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(PlanNode::new(
            Operation::Aggregate {
                input: Box::new(input),
                keys,
                components: self.summary_use.components.clone(),
            },
            shape.aggregate.schema().clone(),
            shape.aggregate.origin().clone(),
        ))
    }

    /// The summary field of the home `Scan` column `column`; `None` for a column of another
    /// node, such as a joined `Scan`.
    fn column(&self, column: &str) -> Option<ColumnName> {
        self.summary_use
            .renames
            .iter()
            .find(|(base, _)| base.as_str() == column)
            .map(|(_, field)| field.clone())
    }

    /// Whether `column` is a column of the home `Scan` that no summary field maps.
    fn is_unmapped(&self, column: &ColumnName) -> bool {
        self.home.contains(column) && self.column(column.as_str()).is_none()
    }

    /// The visible rows of the summary in place of `visible`, the visible rows of the home
    /// dataset: a `Scan` of the summary under the policy chain of the home `Scan`, every base
    /// field mapped (E5-3.5a, E5-6.1 (2)); `None` when `visible` is not a policy chain over a
    /// `Scan`, or a node of it reads a column no summary field maps.
    pub(crate) fn visible_rows(&self, visible: &PlanNode) -> Option<PlanNode> {
        let mut chain = Vec::new();
        let mut node = visible;
        while node.is_row_policy_node() {
            chain.push(node);
            node = node.row_policy_input()?;
        }
        if !matches!(node.operation(), Operation::Scan { .. }) {
            return None;
        }
        chain
            .into_iter()
            .rev()
            .try_fold(
                summary_scan(self.summary_use),
                |input, policy| match policy.operation() {
                    Operation::RowPolicy(_) => self.row_policy(input, policy),
                    _ => self.semi_join(input, policy),
                },
            )
    }

    /// `expression` with its home columns mapped; `None` when one has no summary field.
    pub(crate) fn expression(&self, expression: &Expression) -> Option<Expression> {
        if columns_read(expression)
            .iter()
            .any(|column| self.is_unmapped(column))
        {
            return None;
        }
        Some(renamed(expression, &|column| self.column(column)))
    }

    /// `on` with its home `from_columns` mapped; `None` when one has no summary field.
    fn conditions(&self, on: &[JoinCondition]) -> Option<Vec<JoinCondition>> {
        on.iter()
            .map(|condition| {
                let left = match self.column(condition.left.as_str()) {
                    Some(field) => field,
                    None if self.is_unmapped(&condition.left) => return None,
                    None => condition.left.clone(),
                };
                Some(JoinCondition {
                    left,
                    right: condition.right.clone(),
                })
            })
            .collect()
    }

    /// The `RowPolicy` `base` moved onto `input`, its predicate mapped (E4-6.12); `None` when
    /// it reads a column no summary field maps.
    fn row_policy(&self, input: PlanNode, base: &PlanNode) -> Option<PlanNode> {
        let Operation::RowPolicy(row_policy) = base.operation() else {
            return None;
        };
        let predicate = self.expression(row_policy.predicate())?;
        let schema = input.schema().clone();
        Some(PlanNode::new(
            Operation::RowPolicy(row_policy.mapped(input, predicate)),
            schema,
            base.origin().clone(),
        ))
    }

    /// The propagation `SemiJoin` `base` moved onto `input`, its keys mapped (E4-6.12); `None`
    /// along a temporal relationship, which never uses a summary (VAL-2.19).
    fn semi_join(&self, input: PlanNode, base: &PlanNode) -> Option<PlanNode> {
        let Operation::SemiJoin(semi_join) = base.operation() else {
            return None;
        };
        let on = self.conditions(semi_join.on())?;
        let schema = input.schema().clone();
        Some(PlanNode::new(
            Operation::SemiJoin(semi_join.mapped(input, on)?),
            schema,
            base.origin().clone(),
        ))
    }

    /// The `Join` `base` with `left` as its left input, its `from_columns` mapped; `None` along
    /// a temporal relationship, which never uses a summary (VAL-2.19). Its output schema is the
    /// columns of `left`, then the right columns `base` outputs, as it outputs them, nullable
    /// under a `left` join (E4-4.1).
    fn join(&self, left: PlanNode, base: &PlanNode) -> Option<PlanNode> {
        let Operation::Join {
            right,
            relationship,
            kind,
            on,
            temporal,
            right_prefix,
            ..
        } = base.operation()
        else {
            return None;
        };
        if temporal.is_some() {
            return None;
        }
        let right_names: BTreeSet<&str> = right
            .schema()
            .columns()
            .iter()
            .map(|column| column.name.as_str())
            .collect();
        let mut columns = left.schema().columns().to_vec();
        columns.extend(
            base.schema()
                .columns()
                .iter()
                .filter(|column| right_names.contains(column.name.as_str()))
                .cloned(),
        );
        Some(PlanNode::new(
            Operation::Join {
                left: Box::new(left),
                right: right.clone(),
                relationship: relationship.clone(),
                kind: *kind,
                on: self.conditions(on)?,
                temporal: None,
                right_prefix: right_prefix.clone(),
            },
            OutputSchema::new(columns),
            base.origin().clone(),
        ))
    }

    /// The `Project` of the branch over `input`: every column of `input`, then the computed
    /// dimensions, mapped, with their base columns.
    fn project(&self, input: PlanNode, shape: &BranchShape<'_>) -> Option<PlanNode> {
        let project = shape.project?;
        let computed = shape.computed_dimensions();
        let mut expressions = Vec::new();
        let mut columns = input.schema().columns().to_vec();
        for column in input.schema().columns() {
            expressions.push(NamedExpression {
                name: column.name.clone(),
                expression: column_reference(column.name.as_str())?,
                derived: None,
            });
        }
        for dimension in computed {
            let column = project
                .node
                .schema()
                .columns()
                .iter()
                .find(|column| column.name == dimension.name)?;
            columns.push(column.clone());
            expressions.push(NamedExpression {
                expression: self.expression(&dimension.expression)?,
                ..dimension.clone()
            });
        }
        Some(PlanNode::new(
            Operation::Project {
                input: Box::new(input),
                expressions,
            },
            OutputSchema::new(columns),
            project.node.origin().clone(),
        ))
    }
}
