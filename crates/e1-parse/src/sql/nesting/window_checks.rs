//! The checks of the window functions of a block (SQN-6.2): each expression reads what a
//! `SELECT` item of the block may read.

use menura_representations::query_tree::{QueryWindow, QueryWindowOrder};

use super::block::GroupedKeys;
use super::terms::ungrouped_reference;
use super::windows::SqlWindow;
use crate::sql::expression::SqlExpression;
use crate::sql::position::{Failure, location, outside_subset};
use crate::sql::qualified::check_qualified;
use crate::sql::shape::contents_reading;

/// What the expressions of the window functions of a block may read.
pub(in crate::sql) struct WindowScope<'scope> {
    /// For an aggregated block, its `GROUP BY` entries, which a reference outside an aggregate
    /// must be (SQN-4.2); `None` for an unaggregated block.
    pub(in crate::sql) grouped: Option<&'scope GroupedKeys>,
    /// Whether the block has a join, where every reference is qualified (SQJ-2.4).
    pub(in crate::sql) joined: bool,
    /// The qualifier of the references that stand for scalar subqueries (SQN-2.5).
    pub(in crate::sql) subqueries: &'scope str,
}

/// Whether one of `windows` has an `AGG(…)` term or an ordinary aggregate: it makes its block
/// aggregated (SQN-1.3, SQN-6.2).
pub(in crate::sql) fn windows_aggregate(windows: &[SqlWindow]) -> bool {
    windows
        .iter()
        .flat_map(SqlWindow::expressions)
        .filter_map(|expression| expression.tree().ok())
        .any(|tree| contents_reading(tree, None).aggregates())
}

/// The window functions of a block, `windows`, checked in `scope`.
///
/// # Errors
///
/// The E1-4.12 failure of an expression; `EQRY-05` for a construct the SQL form does not
/// accept, an unqualified reference in a query with a join (SQJ-2.4), or, in an aggregated
/// block, a reference outside every aggregate that is not a `GROUP BY` entry (SQN-6.2).
pub(in crate::sql) fn checked_windows(
    sql: &str,
    windows: Vec<SqlWindow>,
    scope: &WindowScope<'_>,
) -> Result<Vec<QueryWindow>, Failure> {
    windows
        .into_iter()
        .map(|window| {
            let check = |expression: &SqlExpression| checked(sql, expression, scope);
            Ok(QueryWindow {
                function: window.function,
                arguments: window
                    .arguments
                    .iter()
                    .map(check)
                    .collect::<Result<_, _>>()?,
                partition: window
                    .partition
                    .iter()
                    .map(check)
                    .collect::<Result<_, _>>()?,
                order: window
                    .order
                    .iter()
                    .map(|(expression, direction, nulls)| {
                        Ok(QueryWindowOrder {
                            expression: check(expression)?,
                            direction: *direction,
                            nulls: *nulls,
                        })
                    })
                    .collect::<Result<_, Failure>>()?,
                frame: window.frame,
                origin: location(sql, window.start),
            })
        })
        .collect()
}

/// The tree of `expression`, an expression of a window function, checked in `scope`.
fn checked(
    sql: &str,
    expression: &SqlExpression,
    scope: &WindowScope<'_>,
) -> Result<menura_model::expression::Expression, Failure> {
    let tree = expression.tree()?;
    let found = contents_reading(tree, Some(scope.subqueries));
    if let Some(construct) = found.unsupported {
        return Err(outside_subset(sql, expression.start, construct));
    }
    if scope.joined {
        check_qualified(sql, expression, tree)?;
    }
    if let Some(grouped) = scope.grouped
        && let Some(reference) = ungrouped_reference(tree, grouped, scope.subqueries)
    {
        return Err(outside_subset(
            sql,
            expression.start,
            &format!(
                "the reference `{}` in a window function, outside every aggregate and not a \
                 GROUP BY entry,",
                reference.name.text()
            ),
        ));
    }
    Ok(tree.clone())
}
