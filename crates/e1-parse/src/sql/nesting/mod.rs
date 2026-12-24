//! A SQL statement with nested queries (SQN): its common table expressions, derived tables and
//! scalar subqueries, each read by the block parser from its own text, in the order of SQN-2.8.
//!
//! Step (1) checks the bounds of SQN-1.5 first, then reads the structure of the statement and the
//! first pass of every block, reporting the first failure in text order of the whole SQL text.
//! The blocks are then checked one at a time, in text order of their `SELECT` keywords, each
//! through steps (2) to (7). A statement without nested queries is one block, read and checked
//! as E1-4 states.

mod block;
mod bounds;
mod mask;
mod star;
mod structure;
mod walk;

pub(super) use block::{
    GroupedKeys, check_aggregates, check_scalar_items, has_metric_aggregate, having_filter,
    ordering, where_filter,
};

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Identifier};
use menura_representations::query_tree::{
    Correlation, NestedRelation, QueryCte, QueryNesting, QueryTree, ScalarSubquery, SubqueryClause,
};
use menura_representations::time::QueryTime;

use super::lexer::{Token, tokenize};
use super::position::{Failure, location, outside_subset, unparsable};
use super::{BlockContext, CheckedBlock, ReadBlock, checked_tree, read_block};
use bounds::check_bounds;
use mask::{masked, placeholder_qualifier};
use star::{StarRelation, expanded, output_names};
use structure::{Clause, NestedKind, NestedText, QueryText, StatementText, name_key_of};

/// Parses the SQL text `sql` of a query whose time is `time` into the query tree of its
/// top-level block, with its nested queries.
///
/// # Errors
///
/// The first failure in the order of SQN-2.8.
pub(super) fn statement_tree(sql: &str, time: QueryTime) -> Result<QueryTree, Failure> {
    let (tokens, lexical) = tokenize(sql);
    let end = lexical.map_or(sql.len(), |error| error.offset);
    if let Some(failure) = check_bounds(sql, &tokens) {
        return Err(failure);
    }
    let (statement, mut failures) = structure::statement(sql, &tokens, end);
    failures.extend(lexical.map(|error| unparsable(sql, error.offset, error.problem)));
    let qualifier = placeholder_qualifier(sql, &tokens);
    let mut reader = Reader {
        sql,
        tokens: &tokens,
        end,
        qualifier: &qualifier,
        failures,
    };
    let read = statement
        .as_ref()
        .map(|statement| reader.statement(statement));
    if let Some(first) = reader
        .failures
        .into_iter()
        .min_by_key(|failure| failure.offset)
    {
        return Err(first);
    }
    let (Some(statement), Some(read)) = (statement.as_ref(), read) else {
        return Err(unparsable(sql, end, "expected SELECT"));
    };
    let mut checker = Checker {
        sql,
        tokens: &tokens,
        qualifier: &qualifier,
        time,
    };
    checker.statement(statement, read)
}

/// A query after the first pass of its block: the block, its relations as `*` and the second
/// pass read them, and its nested queries, in text order.
struct ReadQuery<'text> {
    text: &'text QueryText,
    block: ReadBlock,
    relations: Vec<Option<NestedRelation>>,
    exposed: Vec<StarRelation>,
    nested: Vec<ReadQuery<'text>>,
}

/// The first passes of the blocks of a statement.
struct Reader<'text> {
    sql: &'text str,
    tokens: &'text [Token],
    end: usize,
    qualifier: &'text str,
    /// Every failure of step (1) found so far.
    failures: Vec<Failure>,
}

/// The first passes of a statement: one per CTE, in order, then the top-level query. `None` for
/// a query whose block or nested query fails.
type ReadStatement<'text> = (Vec<Option<ReadQuery<'text>>>, Option<ReadQuery<'text>>);

impl<'text> Reader<'text> {
    fn statement(&mut self, statement: &'text StatementText) -> ReadStatement<'text> {
        let mut ctes: Vec<Option<ReadQuery<'text>>> = Vec::new();
        for (index, cte) in statement.ctes.iter().enumerate() {
            let scope = Scope {
                ctes: &statement.ctes,
                visible: index,
                read: &ctes,
            };
            let read = self.query(&cte.query, &scope);
            ctes.push(read);
        }
        let scope = Scope {
            ctes: &statement.ctes,
            visible: statement.ctes.len(),
            read: &ctes,
        };
        let top = self.query(&statement.top, &scope);
        (ctes, top)
    }

    /// The first pass of `query` and of its nested queries, its relations resolved in `scope`.
    fn query(
        &mut self,
        query: &'text QueryText,
        scope: &Scope<'_, 'text>,
    ) -> Option<ReadQuery<'text>> {
        let nested: Vec<Option<ReadQuery<'text>>> = query
            .nested
            .iter()
            .map(|nested| self.query(&nested.query, scope))
            .collect();
        let query_end = self
            .tokens
            .get(query.tokens.end)
            .map_or(self.end, |token| token.start)
            .min(self.end);
        let start = self
            .tokens
            .get(query.tokens.start)
            .map_or(self.end, |token| token.start);
        let Some(text) = masked(self.sql, self.tokens, query, self.qualifier, query_end) else {
            self.failures
                .push(outside_subset(self.sql, start, "a nested query this short"));
            return None;
        };
        let block = match read_block(text, query_end) {
            Ok(block) => block,
            Err(failure) => {
                self.failures.push(failure);
                return None;
            }
        };
        let nested: Vec<ReadQuery<'text>> = nested.into_iter().collect::<Option<_>>()?;
        let (relations, exposed) = self.relations(&block, query, &nested, scope);
        let mut block = block;
        block.written.items = expanded(std::mem::take(&mut block.written.items), &exposed);
        Some(ReadQuery {
            text: query,
            block,
            relations,
            exposed,
            nested,
        })
    }

    /// The relations of `block`, whose nested queries are `nested`, resolved in `scope`: each
    /// derived table, CTE reference or unknown relation of one part, and how `*` reads it.
    /// A CTE that names itself or a later CTE is a failure of step (1) (SQN-2.1).
    fn relations(
        &mut self,
        block: &ReadBlock,
        query: &QueryText,
        nested: &[ReadQuery<'text>],
        scope: &Scope<'_, 'text>,
    ) -> (Vec<Option<NestedRelation>>, Vec<StarRelation>) {
        let from = &block.written.from;
        let written =
            std::iter::once(&from.relation).chain(from.joins.iter().map(|join| &join.relation));
        let mut derived = query
            .nested
            .iter()
            .zip(nested)
            .filter(|(text, _)| text.kind == NestedKind::Derived)
            .map(|(_, read)| read);
        let mut relations = Vec::new();
        let mut exposed = Vec::new();
        for (relation, one_part) in written.zip(&from.one_part) {
            let name = relation
                .alias
                .clone()
                .unwrap_or_else(|| relation.dataset.clone());
            let Some(offset) = one_part else {
                relations.push(None);
                exposed.push(StarRelation {
                    name,
                    columns: None,
                });
                continue;
            };
            let is_placeholder =
                relation.dataset.is_delimited() && relation.dataset.text() == self.qualifier;
            let (nested_relation, columns) = if is_placeholder {
                match derived.next() {
                    Some(read) => (
                        NestedRelation::Derived(Box::new(placeholder_tree())),
                        Some(output_names(&read.block.written.items)),
                    ),
                    None => (NestedRelation::Unknown(relation.dataset.clone()), None),
                }
            } else {
                self.cte_relation(&relation.dataset, *offset, scope)
            };
            relations.push(Some(nested_relation));
            exposed.push(StarRelation { name, columns });
        }
        (relations, exposed)
    }

    /// The CTE reference that `name`, a relation of one part at byte `offset`, makes in
    /// `scope`, and its columns; `EQRY-05` recorded for a CTE that names itself or a later
    /// CTE (SQN-2.1).
    fn cte_relation(
        &mut self,
        name: &Identifier,
        offset: usize,
        scope: &Scope<'_, 'text>,
    ) -> (NestedRelation, Option<Vec<Identifier>>) {
        let key = name_key_of(name);
        let position = scope
            .ctes
            .iter()
            .position(|cte| name_key_of(&cte.name) == key);
        match position {
            Some(position) if position < scope.visible => {
                let columns = scope
                    .read
                    .get(position)
                    .and_then(Option::as_ref)
                    .map(|read| output_names(&read.block.written.items));
                (NestedRelation::Cte(position), columns)
            }
            Some(_) => {
                self.failures.push(outside_subset(
                    self.sql,
                    offset,
                    &format!(
                        "the CTE reference `{}`, which names its own or a later CTE (WITH \
                         RECURSIVE),",
                        name.text()
                    ),
                ));
                (NestedRelation::Unknown(name.clone()), None)
            }
            None => (NestedRelation::Unknown(name.clone()), None),
        }
    }
}

/// The CTEs a query can read: those before index `visible`, with their first passes so far.
struct Scope<'scope, 'text> {
    ctes: &'text [structure::CteText],
    visible: usize,
    read: &'scope [Option<ReadQuery<'text>>],
}

/// A tree that stands for a derived table until its query is checked.
fn placeholder_tree() -> QueryTree {
    QueryTree::wide_table(
        Vec::new(),
        Vec::new(),
        menura_representations::time::QueryTime {
            time_zone: menura_representations::time::TimeZoneName::new("UTC"),
            reference_time: None,
            reference_date: None,
        },
        menura_representations::query_tree::QueryTreeParts::default(),
    )
}

/// The second passes of the blocks of a statement, in text order of their `SELECT` keywords.
struct Checker<'text> {
    sql: &'text str,
    tokens: &'text [Token],
    qualifier: &'text str,
    time: QueryTime,
}

impl<'text> Checker<'text> {
    fn statement(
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
        } = read;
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

    /// The second pass of the block of a query read as `role`, with the check of SQN-2.6 on the
    /// correlations of a scalar subquery in a `SELECT` item or `HAVING` of an aggregated block.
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
            correlations,
            ..
        } = checked;
        let mut nesting = self.empty();
        nesting.relations = relations;
        nesting.subqueries = subqueries;
        nesting.having = having;
        nesting.hidden_metrics = hidden;
        let has_nesting = nesting.relations.iter().any(Option::is_some)
            || !nesting.subqueries.is_empty()
            || nesting.having.is_some()
            || !nesting.hidden_metrics.is_empty();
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
        }
    }
}

/// How a block is read: the top-level query, a CTE body or derived table, or a scalar subquery
/// with the exposed names of its containing block and, in a `SELECT` item or `HAVING` of an
/// aggregated block, that block's `GROUP BY` entries.
enum Role<'grouped> {
    Top,
    Nested,
    Scalar {
        outer: Vec<String>,
        grouped: Option<&'grouped GroupedKeys>,
    },
}

/// The name `identifier` of a relation after the upper-case mapping (SQJ-2.3).
fn relation_key(identifier: &Identifier) -> String {
    normalize_unquoted_identifier(identifier.text())
}
