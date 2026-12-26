//! The bounds of SQN-1.5: at most 16 levels of nesting and at most 256 block instances once every
//! CTE reference is counted as a copy of its body. Both are read from the tokens alone, in one
//! pass each, before any other check of the nested queries and before any allocation
//! proportional to the expanded query.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::collections::BTreeMap;
use std::ops::Range;

use crate::sql::expression::name_key;
use crate::sql::lexer::Token;
use crate::sql::position::{Failure, outside_subset};

/// The deepest nesting a query may have (SQN-1.5).
const MAXIMUM_DEPTH: usize = 16;

/// The most block instances a query may have once every CTE reference is counted as a copy of
/// its body (SQN-1.5).
const MAXIMUM_INSTANCES: usize = 256;

/// `EQRY-05` at `/sql` when the statement made of `tokens` is past a bound of SQN-1.5.
pub(super) fn check_bounds(sql: &str, tokens: &[Token]) -> Option<Failure> {
    if let Some(offset) = too_deep(sql, tokens) {
        return Some(outside_subset(
            sql,
            offset,
            &format!("a query with more than {MAXIMUM_DEPTH} levels of nesting"),
        ));
    }
    if instances(sql, tokens) > MAXIMUM_INSTANCES {
        return Some(outside_subset(
            sql,
            0,
            &format!(
                "a query with more than {MAXIMUM_INSTANCES} block instances once every CTE \
                 reference is counted as a copy of its body"
            ),
        ));
    }
    None
}

/// The offset of the first `(` that opens a query past [`MAXIMUM_DEPTH`] levels of nesting.
fn too_deep(sql: &str, tokens: &[Token]) -> Option<usize> {
    // Whether each open parenthesis opens a query, innermost last.
    let mut open: Vec<bool> = Vec::new();
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate() {
        if token.is_symbol('(') {
            let query = tokens
                .get(index + 1)
                .is_some_and(|next| next.is_keyword(sql, "SELECT"));
            if query {
                depth += 1;
                if depth > MAXIMUM_DEPTH {
                    return Some(token.start);
                }
            }
            open.push(query);
        } else if token.is_symbol(')') && open.pop() == Some(true) {
            depth = depth.saturating_sub(1);
        }
    }
    None
}

/// One common table expression found by the scan: its name and the tokens of its body.
struct ScannedCte {
    key: String,
    body: Range<usize>,
}

/// The number of block instances of the statement, saturated just past [`MAXIMUM_INSTANCES`]:
/// the `SELECT` keywords of the top-level query and of every CTE no query references, each
/// reference to a CTE counted as a copy of that CTE's instances.
fn instances(sql: &str, tokens: &[Token]) -> usize {
    let (ctes, top) = scanned(sql, tokens);
    let limit = MAXIMUM_INSTANCES + 1;
    let mut known = Known {
        positions: BTreeMap::new(),
        counts: Vec::with_capacity(ctes.len()),
        referenced: vec![false; ctes.len()],
    };
    for cte in &ctes {
        let count = count_instances(sql, tokens, cte.body.clone(), &mut known).min(limit);
        known
            .positions
            .entry(cte.key.clone())
            .or_insert(known.counts.len());
        known.counts.push(count);
    }
    let mut total = count_instances(sql, tokens, top, &mut known);
    let Known {
        counts, referenced, ..
    } = known;
    for (count, referenced) in counts.iter().zip(&referenced) {
        if !referenced {
            total = total.saturating_add(*count);
        }
    }
    total.min(limit)
}

/// The CTEs counted so far.
struct Known {
    /// The position of the first CTE of each name.
    positions: BTreeMap<String, usize>,
    /// The instances of each CTE counted, in order.
    counts: Vec<usize>,
    /// Whether each CTE is referenced.
    referenced: Vec<bool>,
}

/// The instances of the tokens `range`: its `SELECT` keywords, and for each reference to a CTE
/// of `known`, that CTE's count. Marks each CTE it references.
fn count_instances(sql: &str, tokens: &[Token], range: Range<usize>, known: &mut Known) -> usize {
    let mut total = 0_usize;
    for index in range {
        let Some(token) = tokens.get(index) else {
            break;
        };
        if token.is_keyword(sql, "SELECT") {
            total = total.saturating_add(1);
            continue;
        }
        let after_relation_keyword = index
            .checked_sub(1)
            .and_then(|before| tokens.get(before))
            .is_some_and(|before| before.is_keyword(sql, "FROM") || before.is_keyword(sql, "JOIN"));
        let dotted = tokens
            .get(index + 1)
            .is_some_and(|next| next.is_symbol('.'));
        if !after_relation_keyword || dotted {
            continue;
        }
        let Some(&position) = known.positions.get(&name_key(sql, token)) else {
            continue;
        };
        if let Some(count) = known.counts.get(position) {
            total = total.saturating_add(*count);
        }
        if let Some(flag) = known.referenced.get_mut(position) {
            *flag = true;
        }
    }
    total
}

/// The common table expressions of a statement that starts with `WITH`, each `name AS (…)` at
/// depth 0, and the tokens of its top-level query.
fn scanned(sql: &str, tokens: &[Token]) -> (Vec<ScannedCte>, Range<usize>) {
    let mut ctes = Vec::new();
    if !tokens
        .first()
        .is_some_and(|first| first.is_keyword(sql, "WITH"))
    {
        return (ctes, 0..tokens.len());
    }
    let mut index = 1;
    while let (Some(name), Some(keyword), Some(open)) = (
        tokens.get(index),
        tokens.get(index + 1),
        tokens.get(index + 2),
    ) {
        if !keyword.is_keyword(sql, "AS") || !open.is_symbol('(') {
            break;
        }
        let Some(close) = closing(tokens, index + 2) else {
            break;
        };
        ctes.push(ScannedCte {
            key: name_key(sql, name),
            body: index + 3..close,
        });
        index = close + 1;
        if tokens.get(index).is_some_and(|comma| comma.is_symbol(',')) {
            index += 1;
        } else {
            break;
        }
    }
    (ctes, index..tokens.len())
}

/// The index of the `)` that closes the `(` at `open`.
fn closing(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token.is_symbol('(') {
            depth += 1;
        } else if token.is_symbol(')') {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}
