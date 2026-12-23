//! The joined rows every branch of a SQL-form query with a join reads (SQJ-5.1 steps 1 to 3):
//! the visible rows of the first relation, one `RelationJoin` per join in text order, the
//! `WHERE` filter and the `Project` of the expression dimensions, taken apart so that a rewrite
//! can change a join and rebuild them.

use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::logical_plan::{
    NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn,
};
use menura_representations::names::ColumnPrefix;
use menura_representations::origin::Origin;
use menura_representations::paths::FollowedRelationship;
use menura_representations::query_tree::RelationJoinKind;

/// One join of the joined rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JoinPart {
    /// The visible rows of the relation it names.
    pub(super) right: PlanNode,
    /// The position of that relation in `FROM`.
    pub(super) relation: usize,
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
    /// The joins, in text order.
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
        let mut joins = Vec::new();
        while let Operation::RelationJoin {
            left,
            right,
            relation,
            kind,
            condition,
            relationships,
            right_prefix,
        } = current.operation()
        {
            joins.push(JoinPart {
                right: (**right).clone(),
                relation: *relation,
                kind: *kind,
                written_kind: *kind,
                condition: condition.clone(),
                relationships: relationships.clone(),
                right_prefix: right_prefix.clone(),
                origin: current.origin().clone(),
            });
            current = left;
        }
        if joins.is_empty() {
            return None;
        }
        joins.reverse();
        Some(Self {
            base: current.clone(),
            joins,
            filter,
            computed,
        })
    }

    /// The plan of the joined rows: every schema follows its inputs, a column of a side a join
    /// pads being nullable (SQJ-4.6).
    pub(super) fn plan(&self) -> PlanNode {
        let mut node = self.base.clone();
        for join in &self.joins {
            node = join.node(node);
        }
        if let Some((predicate, origin)) = &self.filter {
            let schema = node.schema().clone();
            node = PlanNode::new(
                Operation::Filter {
                    input: Box::new(node),
                    predicate: predicate.clone(),
                },
                schema,
                origin.clone(),
            );
        }
        match &self.computed {
            Some((computed, computed_columns, origin)) => {
                computed_node(node, computed, computed_columns, origin)
            }
            None => node,
        }
    }
}

impl JoinPart {
    /// The `RelationJoin` of this join with `left`.
    fn node(&self, left: PlanNode) -> PlanNode {
        let mut columns = Vec::new();
        for column in left.schema().columns() {
            let mut column = column.clone();
            column.nullable |= self.written_kind.pads_earlier();
            columns.push(column);
        }
        for column in self.right.schema().columns() {
            let mut column = column.clone();
            column.nullable |= self.written_kind.pads_joined();
            columns.push(column);
        }
        PlanNode::new(
            Operation::RelationJoin {
                left: Box::new(left),
                right: Box::new(self.right.clone()),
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
/// dimensions `computed`, whose columns are `computed_columns`.
pub(super) fn computed_node(
    node: PlanNode,
    computed: &[NamedExpression],
    computed_columns: &[SchemaColumn],
    origin: &Origin,
) -> PlanNode {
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
    PlanNode::new(
        Operation::Project {
            input: Box::new(node),
            expressions,
        },
        OutputSchema::new(columns),
        origin.clone(),
    )
}
