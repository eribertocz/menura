//! The scalar subqueries of a block with ordinary aggregates (SQN-2.5, SQN-4.1). A subquery of
//! `WHERE` filters the rows that each part of the rewrite reads, so it goes with them; one of
//! a `SELECT` item or of `HAVING` is evaluated per group, so it stays in the block that
//! replaces the written one, its correlations reading the `GROUP BY` entries that block
//! holds. Each list is numbered from 1 again, and its placeholders with it.

use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::query_tree::{
    Correlation, QueryFilter, QueryTree, ScalarSubquery, SubqueryClause,
};

use super::terms::{replaced, same};

/// The scalar subqueries of a block, split between the blocks of its rewrite.
#[derive(Debug, Default)]
pub(super) struct Placed {
    /// The subqueries of `WHERE`, for the blocks of the rows.
    pub(super) inner: Vec<ScalarSubquery>,
    /// The placeholder of each subquery of `WHERE`, with its new number.
    pub(super) inner_replacements: Vec<(Expression, Expression)>,
    /// The other subqueries, for the block that replaces the written one.
    pub(super) outer: Vec<ScalarSubquery>,
    /// The placeholder of each other subquery, with its new number.
    pub(super) outer_replacements: Vec<(Expression, Expression)>,
}

/// The scalar subqueries of `tree`, placed; `None` when a placeholder cannot be written.
pub(super) fn placed(tree: &QueryTree) -> Option<Placed> {
    let mut placed = Placed::default();
    let Some(nesting) = tree.nesting() else {
        return Some(placed);
    };
    let qualifier = nesting.subquery_qualifier.as_str();
    for (index, subquery) in nesting.subqueries.iter().enumerate() {
        let (list, replacements) = match subquery.clause {
            SubqueryClause::Where => (&mut placed.inner, &mut placed.inner_replacements),
            SubqueryClause::Select | SubqueryClause::Having => {
                (&mut placed.outer, &mut placed.outer_replacements)
            }
        };
        list.push(subquery.clone());
        replacements.push((
            placeholder(qualifier, index.saturating_add(1))?,
            placeholder(qualifier, list.len())?,
        ));
    }
    Some(placed)
}

/// The placeholder that stands for the scalar subquery `number`, from 1.
fn placeholder(qualifier: &str, number: usize) -> Option<Expression> {
    Some(Expression::Reference(Reference {
        qualifier: Some(Identifier::delimited(qualifier)?),
        name: Identifier::delimited(&number.to_string())?,
    }))
}

/// The filters of `tree`, each placeholder of a subquery of `WHERE` renumbered.
pub(super) fn inner_filters(tree: &QueryTree, placed: &Placed) -> Vec<QueryFilter> {
    tree.filters()
        .iter()
        .map(|filter| QueryFilter {
            expression: replaced(&filter.expression, &placed.inner_replacements),
            ..filter.clone()
        })
        .collect()
}

/// The subqueries of `placed` for the block that replaces the written one, each correlation
/// reading the column that `keys` gives its `GROUP BY` entry; `None` when a correlation reads
/// none (SQN-2.6).
pub(super) fn outer_subqueries(
    placed: &Placed,
    keys: &[(Expression, Expression)],
) -> Option<Vec<ScalarSubquery>> {
    placed
        .outer
        .iter()
        .map(|subquery| {
            let correlations = subquery
                .correlations
                .iter()
                .map(|correlation| {
                    Some(Correlation {
                        outer: key_column(&correlation.outer, keys)?,
                        ..correlation.clone()
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(ScalarSubquery {
                correlations,
                ..subquery.clone()
            })
        })
        .collect()
}

/// The column that `keys` gives the `GROUP BY` entry that `outer` reads.
fn key_column(outer: &Reference, keys: &[(Expression, Expression)]) -> Option<Reference> {
    let written = Expression::Reference(outer.clone());
    keys.iter().find_map(|(key, column)| match column {
        Expression::Reference(reference) if same(key, &written) || same_field(key, outer) => {
            Some(reference.clone())
        }
        _ => None,
    })
}

/// Whether `key` is a reference to the field `outer` reads, one of the two unqualified.
fn same_field(key: &Expression, outer: &Reference) -> bool {
    let Expression::Reference(key) = key else {
        return false;
    };
    (key.qualifier.is_none() || outer.qualifier.is_none())
        && same(
            &Expression::Reference(Reference {
                qualifier: None,
                name: key.name.clone(),
            }),
            &Expression::Reference(Reference {
                qualifier: None,
                name: outer.name.clone(),
            }),
        )
}

/// `tree` with the scalar subqueries `subqueries`.
pub(super) fn with_subqueries(tree: QueryTree, subqueries: Vec<ScalarSubquery>) -> QueryTree {
    let mut nesting = tree.nesting().cloned();
    if let Some(nesting) = nesting.as_mut() {
        nesting.subqueries = subqueries;
    }
    tree.with_nesting(nesting)
}
