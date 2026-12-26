//! The joined rows every branch of a SQL-form query with a join reads (SQJ-5.1 steps 1 to 3):
//! the visible rows of each relation, one `RelationJoin` per join over the join tree
//! (SQJ-5.10), the `WHERE` filter and the `Project` of the expression dimensions, taken apart
//! so that a rewrite can change a join and rebuild them.

use std::collections::BTreeMap;

use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::logical_plan::{
    NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn,
};
use menura_representations::names::ColumnPrefix;
use menura_representations::origin::Origin;
use menura_representations::paths::FollowedRelationship;
use menura_representations::query_tree::{JoinSides, RelationJoinKind, join_order};

use crate::checked::{self, node};

/// One join of the joined rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JoinPart {
    /// The visible rows of the relation it names: the first relation of its right input.
    pub(super) right: PlanNode,
    /// The position of that relation in `FROM`.
    pub(super) relation: usize,
    /// Its left and right inputs (SQJ-2.14), read from the plan, which does not record whether
    /// a cross join is that of a comma: the plan of the join tree does not depend on it.
    pub(super) sides: JoinSides,
    /// Its kind, `inner` once E5-3.3 changes it.
    pub(super) kind: RelationJoinKind,
    /// Its kind as the query writes it, which decides which columns are nullable (SQJ-4.6).
    pub(super) written_kind: RelationJoinKind,
    /// Its `ON` condition over the plan columns.
    pub(super) condition: Option<Expression>,
    /// The relationships it follows (SQJ-4.2).
    pub(super) relationships: Vec<FollowedRelationship>,
    /// The prefix of the columns of `right`.
    pub(super) right_prefix: ColumnPrefix,
    /// Its origin.
    pub(super) origin: Origin,
}

/// The joined rows, taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SharedRows {
    /// The visible rows of the first relation.
    pub(super) base: PlanNode,
    /// The joins, in the text order of the relations they name.
    pub(super) joins: Vec<JoinPart>,
    /// The `WHERE` filter and its origin.
    pub(super) filter: Option<(Expression, Origin)>,
    /// The expression dimensions, with their columns, and the origin of their `Project`.
    pub(super) computed: Option<(Vec<NamedExpression>, Vec<SchemaColumn>, Origin)>,
}

impl SharedRows {
    /// The joined rows of `node`, the input of a branch `Deduplicate` or `Aggregate`; `None`
    /// when it is not made of the nodes E4 builds for them.
    pub(super) fn of(node: &PlanNode) -> Option<Self> {
        let mut current = node;
        let mut computed = None;
        let mut filter = None;
        if let Operation::Project { input, expressions } = current.operation() {
            let passed = input.schema().columns().len();
            let columns = current.schema().columns().get(passed..)?.to_vec();
            let expressions = expressions.get(passed..)?.to_vec();
            computed = Some((expressions, columns, current.origin().clone()));
            current = input;
        }
        if let Operation::Filter { input, predicate } = current.operation()
            && matches!(input.operation(), Operation::RelationJoin { .. })
        {
            filter = Some((predicate.clone(), current.origin().clone()));
            current = input;
        }
        let (base, joins) = join_parts(current)?;
        Some(Self {
            base,
            joins,
            filter,
            computed,
        })
    }

    /// The plan of the joined rows: one `RelationJoin` per join in join order, each over the
    /// rows of its two inputs, every schema following its inputs, a column of a side a join
    /// pads being nullable (SQJ-4.6); `None` when an input of a join is missing, or when a node's
    /// schema breaks its operation's (E4-3).
    pub(super) fn plan(&self) -> Option<PlanNode> {
        let mut inputs: BTreeMap<usize, PlanNode> = BTreeMap::new();
        inputs.insert(0, self.base.clone());
        for join in &self.joins {
            inputs.insert(join.relation, join.right.clone());
        }
        let sides: Vec<JoinSides> = self.joins.iter().map(|join| join.sides.clone()).collect();
        for index in join_order(&sides) {
            let join = self.joins.get(index)?;
            let left = inputs.remove(&join.sides.left.start)?;
            let right = inputs.remove(&join.sides.right.start)?;
            inputs.insert(join.sides.left.start, join.node(left, right)?);
        }
        let mut node = inputs.remove(&0)?;
        if let Some((predicate, origin)) = &self.filter {
            node = PlanNode::filter(node, predicate.clone(), origin.clone());
        }
        match &self.computed {
            Some((computed, computed_columns, origin)) => {
                computed_node(node, computed, computed_columns, origin)
            }
            None => Some(node),
        }
    }
}

/// The visible rows of the first relation under `node`, the root of the joins, and every join
/// of the tree, in the text order of the relations they name; `None` when `node` holds no
/// join. The inputs of each join are read from the tree: the relation a `RelationJoin` names
/// starts its right input, which holds that relation and one more per join inside it.
fn join_parts(node: &PlanNode) -> Option<(PlanNode, Vec<JoinPart>)> {
    let mut base = None;
    let mut joins = Vec::new();
    let mut pending = vec![(node, 0_usize)];
    while let Some((current, start)) = pending.pop() {
        let Operation::RelationJoin {
            left,
            right,
            relation,
            kind,
            condition,
            relationships,
            right_prefix,
        } = current.operation()
        else {
            if start == 0 {
                base = Some(current.clone());
            }
            continue;
        };
        let end = relation
            .saturating_add(joins_under(right))
            .saturating_add(1);
        joins.push(JoinPart {
            right: first_rows(right).clone(),
            relation: *relation,
            sides: JoinSides {
                left: start..*relation,
                right: *relation..end,
                comma: false,
            },
            kind: *kind,
            written_kind: *kind,
            condition: condition.clone(),
            relationships: relationships.clone(),
            right_prefix: right_prefix.clone(),
            origin: current.origin().clone(),
        });
        pending.push((right, *relation));
        pending.push((left, start));
    }
    if joins.is_empty() {
        return None;
    }
    joins.sort_by_key(|join| join.relation);
    Some((base?, joins))
}

/// The rows of the first relation under `node`: `node` itself unless it is a `RelationJoin`.
fn first_rows(node: &PlanNode) -> &PlanNode {
    let mut current = node;
    while let Operation::RelationJoin { left, .. } = current.operation() {
        current = left;
    }
    current
}

/// The number of `RelationJoin` nodes of the join tree rooted at `node`.
fn joins_under(node: &PlanNode) -> usize {
    let mut count: usize = 0;
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if let Operation::RelationJoin { left, right, .. } = current.operation() {
            count = count.saturating_add(1);
            pending.push(left);
            pending.push(right);
        }
    }
    count
}

impl JoinPart {
    /// The `RelationJoin` of this join of `left`, the rows of its left input, with `right`,
    /// those of its right input; `None` when its schema breaks its operation's (E4-3).
    fn node(&self, left: PlanNode, right: PlanNode) -> Option<PlanNode> {
        let mut columns = Vec::new();
        for column in left.schema().columns() {
            let mut column = column.clone();
            column.nullable |= self.written_kind.pads_earlier();
            columns.push(column);
        }
        for column in right.schema().columns() {
            let mut column = column.clone();
            column.nullable |= self.written_kind.pads_joined();
            columns.push(column);
        }
        node(
            Operation::RelationJoin {
                left: Box::new(left),
                right: Box::new(right),
                relation: self.relation,
                kind: self.kind,
                condition: self.condition.clone(),
                relationships: self.relationships.clone(),
                right_prefix: self.right_prefix.clone(),
            },
            OutputSchema::new(columns),
            self.origin.clone(),
        )
    }
}

/// The `Project` over `node` that passes its columns through and computes the expression
/// dimensions `computed`, whose columns are `computed_columns`; `None` when
/// its schema breaks its operation's (E4-3).
pub(super) fn computed_node(
    node: PlanNode,
    computed: &[NamedExpression],
    computed_columns: &[SchemaColumn],
    origin: &Origin,
) -> Option<PlanNode> {
    let mut expressions: Vec<NamedExpression> = node
        .schema()
        .columns()
        .iter()
        .filter_map(|column| {
            Some(NamedExpression {
                name: column.name.clone(),
                expression: Expression::Reference(Reference {
                    qualifier: None,
                    name: Identifier::delimited(column.name.as_str())?,
                }),
                derived: None,
            })
        })
        .collect();
    expressions.extend(computed.iter().cloned());
    let mut columns = node.schema().columns().to_vec();
    columns.extend(computed_columns.iter().cloned());
    checked::node(
        Operation::Project {
            input: Box::new(node),
            expressions,
        },
        OutputSchema::new(columns),
        origin.clone(),
    )
}
