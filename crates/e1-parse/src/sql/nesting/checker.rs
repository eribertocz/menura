//! The second pass of a statement with nested queries: its blocks checked one at a time, in
//! text order of their `SELECT` keywords, each through steps (2) to (7) of SQN-2.8.

use menura_model::expression::Expression;
use menura_representations::query_tree::{
    Correlation, NestedRelation, QueryCte, QueryNesting, QueryTree, ScalarSubquery,
    SetOperationQuery, SubqueryClause,
};
use menura_representations::time::QueryTime;

use super::block::GroupedKeys;
use super::structure::{Clause, NestedKind, NestedText, QueryText, StatementText};
use super::{ReadQuery, ReadStatement, Role, relation_key};
use crate::sql::lexer::Token;
use crate::sql::position::{Failure, location, outside_subset, unparsable};
use crate::sql::{BlockContext, CheckedBlock, ReadBlock, checked_tree};

/// The second passes of the blocks of a statement, in text order of their `SELECT` keywords.
pub(super) struct Checker<'text> {
    pub(super) sql: &'text str,
    pub(super) tokens: &'text [Token],
    pub(super) qualifier: &'text str,
    pub(super) time: QueryTime,
}

impl<'text> Checker<'text> {
    pub(super) fn statement(
        &mut self,
        statement: &StatementText,
        (ctes, top): ReadStatement<'text>,
    ) -> Result<QueryTree, Failure> {
        let mut checked_ctes = Vec::new();
        for (cte, read) in statement.ctes.iter().zip(ctes) {
            let read = read.ok_or_else(|| unparsable(self.sql, cte.offset, "expected a query"))?;
            let (tree, _) = self.query(read, &Role::Nested)?;
            checked_ctes.push(QueryCte {
                name: cte.name.clone(),
                query: tree,
                origin: location(self.sql, cte.offset),
            });
        }
        let top = top.ok_or_else(|| unparsable(self.sql, 0, "expected a query"))?;
        let (tree, _) = self.query(top, &Role::Top)?;
        if checked_ctes.is_empty() {
            return Ok(tree);
        }
        let mut nesting = tree.nesting().cloned().unwrap_or_else(|| self.empty());
        nesting.ctes = checked_ctes;
        Ok(tree.with_nesting(Some(nesting)))
    }

    /// The tree of `read`, with its nested queries, each checked after it, and the
    /// correlations of a scalar subquery.
    fn query(
        &mut self,
        read: ReadQuery<'text>,
        role: &Role<'_>,
    ) -> Result<(QueryTree, Vec<Correlation>), Failure> {
        let ReadQuery {
            text,
            block,
            mut relations,
            exposed,
            nested,
            operands,
        } = read;
        if let Some(operands) = operands {
            return self.set_operation(text, block, *operands, role);
        }
        let checked = self.checked_block(block, text, role)?;
        let names: Vec<String> = exposed
            .iter()
            .map(|relation| relation_key(&relation.name))
            .collect();
        let mut derived = relations
            .iter_mut()
            .filter_map(|relation| match relation {
                Some(NestedRelation::Derived(tree)) => Some(tree),
                _ => None,
            })
            .collect::<Vec<_>>()
            .into_iter();
        let mut subqueries = Vec::new();
        for (nested_text, read) in text.nested.iter().zip(nested) {
            match nested_text.kind {
                NestedKind::Derived => {
                    let (tree, _) = self.query(read, &Role::Nested)?;
                    if let Some(slot) = derived.next() {
                        **slot = tree;
                    }
                }
                NestedKind::Scalar(clause) => {
                    let grouped = (checked.aggregated
                        && matches!(clause, Clause::Select | Clause::Having))
                    .then_some(&checked.grouped);
                    let role = Role::Scalar {
                        outer: names.clone(),
                        grouped,
                    };
                    subqueries.push(self.scalar_subquery(read, &role, clause, nested_text)?);
                }
            }
        }
        drop(derived);
        Ok(self.assembled(checked, relations, subqueries))
    }

    /// The tree of the block `block` that returns the result of the set operation of `text`,
    /// read as `role`: its operands first, in text order, then its `ORDER BY` and `LIMIT`,
    /// which name only output names and positions (SQN-2.8, SQN-4.9).
    fn set_operation(
        &mut self,
        text: &QueryText,
        block: ReadBlock,
        (left, right): (ReadQuery<'text>, ReadQuery<'text>),
        role: &Role<'_>,
    ) -> Result<(QueryTree, Vec<Correlation>), Failure> {
        let left_role = match role {
            Role::Operand => Role::Operand,
            _ => Role::Nested,
        };
        let (left, _) = self.query(left, &left_role)?;
        let (right, _) = self.query(right, &Role::Operand)?;
        if let Some(entry) = block
            .written
            .order
            .iter()
            .find(|entry| !entry.names_an_output())
        {
            return Err(outside_subset(
                self.sql,
                entry.offset(),
                "an ORDER BY item of a set operation that is no output name or position",
            ));
        }
        let checked = self.checked_block(block, text, role)?;
        let Some(operation) = &text.operation else {
            return Err(unparsable(self.sql, 0, "expected a set operation"));
        };
        let operator = self
            .tokens
            .get(operation.operator_token)
            .map_or(0, |token| token.start);
        let query = SetOperationQuery {
            operator: operation.operator,
            all: operation.all,
            left: Box::new(left),
            right: Box::new(right),
            origin: location(self.sql, operator),
        };
        let relations = vec![Some(NestedRelation::SetOperation(Box::new(query)))];
        Ok(self.assembled(checked, relations, Vec::new()))
    }

    /// The second pass of the block of a query read as `role`, with the check of SQN-2.6 on the correlations of a
    /// scalar subquery in a `SELECT` item or `HAVING` of an aggregated block.
    fn checked_block(
        &self,
        block: ReadBlock,
        text: &QueryText,
        role: &Role<'_>,
    ) -> Result<CheckedBlock, Failure> {
        let outer = match role {
            Role::Scalar { outer, .. } => Some(outer.as_slice()),
            _ => None,
        };
        let context = BlockContext {
            subqueries: self.qualifier,
            nested: !matches!(role, Role::Top),
            outer,
            named: !matches!(role, Role::Operand),
        };
        let ReadBlock {
            sql,
            tokens,
            written,
        } = block;
        let checked = checked_tree(&sql, &tokens, written, &context, self.time.clone())?;
        if let Role::Scalar {
            grouped: Some(grouped),
            ..
        } = role
        {
            self.check_correlated_groups(&checked, grouped, text)?;
        }
        Ok(checked)
    }

    /// The scalar subquery `read`, written in `clause` at `nested_text` (SQN-2.5).
    fn scalar_subquery(
        &mut self,
        read: ReadQuery<'text>,
        role: &Role<'_>,
        clause: Clause,
        nested_text: &NestedText,
    ) -> Result<ScalarSubquery, Failure> {
        let (query, correlations) = self.query(read, role)?;
        let open = self
            .tokens
            .get(nested_text.open)
            .map_or(0, |token| token.start);
        Ok(ScalarSubquery {
            query,
            correlations,
            clause: match clause {
                Clause::Where => SubqueryClause::Where,
                Clause::Having => SubqueryClause::Having,
                _ => SubqueryClause::Select,
            },
            origin: location(self.sql, open),
        })
    }

    /// The tree of `checked` with its nesting, when it has any, and its correlations.
    fn assembled(
        &self,
        checked: CheckedBlock,
        relations: Vec<Option<NestedRelation>>,
        subqueries: Vec<ScalarSubquery>,
    ) -> (QueryTree, Vec<Correlation>) {
        let CheckedBlock {
            tree,
            having,
            hidden,
            hidden_dimensions,
            correlations,
            aggregated,
            distinct,
            windows,
            ..
        } = checked;
        let mut nesting = self.empty();
        nesting.relations = relations;
        nesting.subqueries = subqueries;
        nesting.having = having;
        nesting.hidden_metrics = hidden;
        nesting.hidden_dimensions = hidden_dimensions;
        nesting.unaggregated = !aggregated;
        nesting.distinct = distinct;
        nesting.windows = windows;
        let has_nesting = nesting.relations.iter().any(Option::is_some)
            || !nesting.subqueries.is_empty()
            || nesting.having.is_some()
            || !nesting.hidden_metrics.is_empty()
            || nesting.unaggregated
            || nesting.distinct
            || !nesting.windows.is_empty();
        (
            tree.with_nesting(has_nesting.then_some(nesting)),
            correlations,
        )
    }

    /// `EQRY-05` unless each outer side of the correlations of `checked`, a scalar subquery in a
    /// `SELECT` item or `HAVING` of an aggregated block, is written as a `GROUP BY` entry of that
    /// block, `grouped` (SQN-2.6).
    fn check_correlated_groups(
        &self,
        checked: &CheckedBlock,
        grouped: &GroupedKeys,
        text: &QueryText,
    ) -> Result<(), Failure> {
        let start = self
            .tokens
            .get(text.tokens.start)
            .map_or(0, |token| token.start);
        for correlation in &checked.correlations {
            if !grouped.contains(&Expression::Reference(correlation.outer.clone())) {
                return Err(outside_subset(
                    self.sql,
                    start,
                    &format!(
                        "the outer reference `{}`, which is not a GROUP BY entry of the \
                         containing block,",
                        correlation.outer.name.text()
                    ),
                ));
            }
        }
        Ok(())
    }

    /// A nesting with no nested query.
    fn empty(&self) -> QueryNesting {
        QueryNesting {
            ctes: Vec::new(),
            relations: Vec::new(),
            subqueries: Vec::new(),
            subquery_qualifier: self.qualifier.to_owned(),
            having: None,
            hidden_metrics: Vec::new(),
            hidden_dimensions: Vec::new(),
            unaggregated: false,
            distinct: false,
            windows: Vec::new(),
        }
    }
}
