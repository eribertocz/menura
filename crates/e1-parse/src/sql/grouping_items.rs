//! Step 5a of E1-4.11 (SQG-4.1): the `GROUPING (…)` calls of each grouping item, resolved to
//! the keys they name (SQG-3.1, SQG-3.4).

use menura_model::expression::Expression;
use menura_representations::grouping::MAXIMUM_GROUPING_ARGUMENTS;

use super::expression::SqlExpression;
use super::grouping::{Items, non_aggregated_match};
use super::grouping_calls::{GroupingArgument, GroupingCall};
use super::items::ItemKind;
use super::lexer::Token;
use super::position::{Failure, outside_subset};

/// For each item, in `SELECT` order, the arguments of each of its `GROUPING (…)` calls as item
/// positions, in text order; empty for an item that is not a grouping item.
///
/// # Errors
///
/// `EQRY-05` at the first call, in `SELECT` order then text order, with no argument or more
/// than 31, or at its first argument that is a position or names no non-aggregated item
/// (SQG-3.4).
pub(super) fn grouping_calls_of_items(
    sql: &str,
    tokens: &[Token],
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
) -> Result<Vec<Vec<Vec<usize>>>, Failure> {
    items
        .iter()
        .map(|checked| {
            if checked.kind != ItemKind::Grouping {
                return Ok(Vec::new());
            }
            checked
                .item
                .expression
                .grouping_calls
                .as_slice()
                .iter()
                .map(|call| call_keys(sql, tokens, call, items, key))
                .collect()
        })
        .collect()
}

/// The item positions that the arguments of `call` name, in order.
fn call_keys(
    sql: &str,
    tokens: &[Token],
    call: &GroupingCall,
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
) -> Result<Vec<usize>, Failure> {
    let offset = tokens.get(call.name).map_or(0, |token| token.start);
    let arguments = call.parsed.len();
    if arguments == 0 || arguments > MAXIMUM_GROUPING_ARGUMENTS {
        return Err(outside_subset(
            sql,
            offset,
            &format!(
                "GROUPING (…) with {arguments} arguments, not 1 to {MAXIMUM_GROUPING_ARGUMENTS},"
            ),
        ));
    }
    call.parsed
        .iter()
        .map(|argument| match argument {
            GroupingArgument::Position { offset } => Err(outside_subset(
                sql,
                *offset,
                "a position as an argument of GROUPING (…)",
            )),
            GroupingArgument::Expression(expression) => {
                expression.tree()?;
                non_aggregated_match(key(expression).as_ref(), items).ok_or_else(|| {
                    outside_subset(
                        sql,
                        expression.start,
                        &format!(
                            "the GROUPING argument `{}`, which is not a non-aggregated SELECT \
                             item,",
                            expression.text
                        ),
                    )
                })
            }
        })
        .collect()
}
