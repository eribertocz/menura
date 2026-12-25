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
mod checker;
mod mask;
mod star;
mod structure;
mod terms;
mod walk;
mod window_checks;
mod windows;

pub(super) use block::{GroupedKeys, check_scalar_items, has_metric_aggregate, where_filter};
pub(super) use terms::{OrderedBlock, having_filter, ordering};
pub(super) use window_checks::{WindowScope, checked_windows, windows_aggregate};
pub(super) use windows::SqlWindow;

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::Identifier;
use menura_representations::query_tree::{NestedRelation, QueryTree, SetOperationQuery};
use menura_representations::time::QueryTime;

use super::lexer::{Token, tokenize};
use super::position::{Failure, location, outside_subset, unparsable};
use super::{ReadBlock, read_block};
use bounds::check_bounds;
use checker::Checker;
use mask::{masked, placeholder_qualifier, set_operation_shell};
use star::{StarRelation, expanded, output_names};
use structure::{NestedKind, QueryText, SetOperationText, StatementText, name_key_of};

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
    /// The operands of a set operation, whose block returns its result (SQN-5).
    operands: Option<Box<(ReadQuery<'text>, ReadQuery<'text>)>>,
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
        if let Some(operation) = &query.operation {
            return self.set_operation(query, operation, scope);
        }
        let nested: Vec<Option<ReadQuery<'text>>> = query
            .nested
            .iter()
            .map(|nested| self.query(&nested.query, scope))
            .collect();
        let (start, query_end) = self.bounds(query);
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
        block.written.windows =
            self.windows(query, query_end, !block.written.from.joins.is_empty())?;
        block.written.items = expanded(std::mem::take(&mut block.written.items), &exposed);
        Some(ReadQuery {
            text: query,
            block,
            relations,
            exposed,
            nested,
            operands: None,
        })
    }

    /// The window functions of `query`, whose text ends at byte `query_end`, read in text
    /// order, in a query with a join when `joined`. `None`, with its failure recorded, when
    /// one does not read.
    fn windows(
        &mut self,
        query: &QueryText,
        query_end: usize,
        joined: bool,
    ) -> Option<Vec<SqlWindow>> {
        windows::read_windows(self.sql, self.tokens, &query.windows, (query_end, joined))
            .map_err(|failure| self.failures.push(failure))
            .ok()
    }

    /// The first passes of the operands of `operation`, the set operation of `query`, then of
    /// the block that returns its result: `SELECT *` over the operation, named by the
    /// qualifier, with its `ORDER BY` and `LIMIT` (SQN-5).
    fn set_operation(
        &mut self,
        query: &'text QueryText,
        operation: &'text SetOperationText,
        scope: &Scope<'_, 'text>,
    ) -> Option<ReadQuery<'text>> {
        let left = self.query(&operation.left, scope);
        let right = self.query(&operation.right, scope);
        let mut block = self.shell(query, operation)?;
        let (left, right) = (left?, right?);
        let relation = &block.written.from.relation;
        let exposed = vec![StarRelation {
            name: relation
                .alias
                .clone()
                .unwrap_or_else(|| relation.dataset.clone()),
            columns: Some(output_names(&left.block.written.items)),
        }];
        block.written.items = expanded(std::mem::take(&mut block.written.items), &exposed);
        let names = output_names(&block.written.items);
        for (item, name) in block.written.items.iter_mut().zip(names) {
            item.alias = Some(name);
        }
        let placeholder = SetOperationQuery {
            operator: operation.operator,
            all: operation.all,
            left: Box::new(placeholder_tree()),
            right: Box::new(placeholder_tree()),
            origin: location(self.sql, 0),
        };
        Some(ReadQuery {
            text: query,
            block,
            relations: vec![Some(NestedRelation::SetOperation(Box::new(placeholder)))],
            exposed,
            nested: Vec::new(),
            operands: Some(Box::new((left, right))),
        })
    }

    /// The first pass of the block that returns the result of `operation`, the set operation
    /// of `query`.
    fn shell(&mut self, query: &QueryText, operation: &SetOperationText) -> Option<ReadBlock> {
        let (start, query_end) = self.bounds(query);
        let shell = set_operation_shell(
            self.sql,
            self.tokens,
            query,
            operation.tail.clone(),
            self.qualifier,
            query_end,
        );
        let Some(text) = shell else {
            self.failures.push(outside_subset(
                self.sql,
                start,
                "a set operation this short",
            ));
            return None;
        };
        read_block(text, query_end)
            .map_err(|failure| self.failures.push(failure))
            .ok()
    }

    /// The offset of the first byte of `query` and the offset where its text ends.
    fn bounds(&self, query: &QueryText) -> (usize, usize) {
        let query_end = self
            .tokens
            .get(query.tokens.end)
            .map_or(self.end, |token| token.start)
            .min(self.end);
        let start = self
            .tokens
            .get(query.tokens.start)
            .map_or(self.end, |token| token.start);
        (start, query_end)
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

/// How a block is read: the top-level query; a CTE body, derived table or first operand; a later
/// operand, whose output names are unused (SQN-5.2); or a scalar subquery, with the exposed names
/// of the block that contains it and, when that block is aggregated, its `GROUP BY` entries.
enum Role<'grouped> {
    Top,
    Nested,
    Operand,
    Scalar {
        outer: Vec<String>,
        grouped: Option<&'grouped GroupedKeys>,
    },
}

/// The name `identifier` of a relation after the upper-case mapping (SQJ-2.3).
fn relation_key(identifier: &Identifier) -> String {
    normalize_unquoted_identifier(identifier.text())
}
