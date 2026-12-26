//! The window functions of a block (SQN-6.1, SQN-6.3, SQN-6.4): each call read from its own
//! tokens, which the block parser reads as a placeholder reference.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_representations::logical_plan::{WindowFrame, WindowFunction};

use super::structure::WindowText;
use crate::sql::expression::{SqlExpression, parse_expression};
use crate::sql::lexer::{Token, TokenKind};
use crate::sql::position::{Failure, outside_subset};

/// A window function as written: its function, its expressions and its frame.
pub(in crate::sql) struct SqlWindow {
    /// The function.
    pub(in crate::sql) function: WindowFunction,
    /// Its arguments that are expressions: `x`, then the `default` of `LAG` and `LEAD`.
    pub(in crate::sql) arguments: Vec<SqlExpression>,
    /// Its `PARTITION BY` expressions.
    pub(in crate::sql) partition: Vec<SqlExpression>,
    /// Its `ORDER BY` items.
    pub(in crate::sql) order: Vec<(SqlExpression, Direction, NullsOrder)>,
    /// Its frame, when written.
    pub(in crate::sql) frame: Option<WindowFrame>,
    /// The offset of its function name.
    pub(in crate::sql) start: usize,
}

impl SqlWindow {
    /// Its expressions, in written order.
    pub(in crate::sql) fn expressions(&self) -> impl Iterator<Item = &SqlExpression> {
        self.arguments
            .iter()
            .chain(&self.partition)
            .chain(self.order.iter().map(|(expression, _, _)| expression))
    }

    /// Its expressions, in written order, to change.
    pub(in crate::sql) fn expressions_mut(&mut self) -> impl Iterator<Item = &mut SqlExpression> {
        self.arguments
            .iter_mut()
            .chain(&mut self.partition)
            .chain(self.order.iter_mut().map(|(expression, _, _)| expression))
    }
}

mod clause;

/// The tokens of one window function and the text they belong to.
struct Reader<'text> {
    sql: &'text str,
    tokens: &'text [Token],
    end: usize,
}

/// Reads `windows`, the window functions of a query of the statement `sql`, made of `tokens`,
/// in text order; the query text ends at byte `end`, and is a query with a join when
/// `joined`, whose expressions are then made such (SQJ-2.4).
///
/// # Errors
///
/// The failure of the first that does not read, as [`read_window`] states.
pub(super) fn read_windows(
    sql: &str,
    tokens: &[Token],
    windows: &[WindowText],
    (end, joined): (usize, bool),
) -> Result<Vec<SqlWindow>, Failure> {
    windows
        .iter()
        .map(|window| {
            let mut read = read_window(sql, tokens, window, end)?;
            if joined {
                for expression in read.expressions_mut() {
                    expression.join_query(sql);
                }
            }
            Ok(read)
        })
        .collect()
}

/// Reads the window function `window` of the statement `sql`, made of `tokens` and read up to
/// byte `end`.
///
/// # Errors
///
/// `EQRY-05` for a function SQN-6.1 does not list or the wrong number of arguments, `DISTINCT`,
/// `FILTER` or `WITHIN GROUP` with `OVER`, an `n` or offset that is not a positive integer
/// literal of at most 2^31 − 1, a frame SQN-6.3 does not list or one on a ranking or offset
/// function, or an expression that does not parse.
fn read_window(
    sql: &str,
    tokens: &[Token],
    window: &WindowText,
    end: usize,
) -> Result<SqlWindow, Failure> {
    let reader = Reader { sql, tokens, end };
    let start = reader.offset(window.name);
    let name = tokens
        .get(window.name)
        .map(|token| token.text(sql).to_ascii_uppercase())
        .unwrap_or_default();
    if name == "FILTER" || name == "GROUP" {
        return Err(outside_subset(
            sql,
            start,
            "a FILTER or WITHIN GROUP form with OVER",
        ));
    }
    let arguments = reader.split(window.open + 1..window.close);
    if let Some(first) = arguments.first()
        && tokens
            .get(first.start)
            .is_some_and(|token| token.is_keyword(sql, "DISTINCT"))
    {
        return Err(outside_subset(sql, start, "DISTINCT with OVER"));
    }
    let (function, arguments) = reader.function(&name, &arguments, start)?;
    let (partition, order, frame) = reader.over(window.close + 3..window.end)?;
    if frame.is_some() && function.ignores_frame() {
        return Err(outside_subset(
            sql,
            start,
            "a frame on a ranking function, LAG or LEAD",
        ));
    }
    Ok(SqlWindow {
        function,
        arguments,
        partition,
        order,
        frame,
        start,
    })
}

impl Reader<'_> {
    pub(super) fn offset(&self, index: usize) -> usize {
        self.tokens.get(index).map_or(self.end, |token| token.start)
    }

    pub(super) fn is_word(&self, index: usize, word: &str) -> bool {
        self.tokens
            .get(index)
            .is_some_and(|token| token.is_keyword(self.sql, word))
    }

    /// The ranges of the comma-separated parts of `range`, at its depth 0; none when it is
    /// empty.
    pub(super) fn split(&self, range: Range<usize>) -> Vec<Range<usize>> {
        let mut parts = Vec::new();
        if range.is_empty() {
            return parts;
        }
        let mut depth = 0_usize;
        let mut start = range.start;
        for index in range.clone() {
            let Some(token) = self.tokens.get(index) else {
                break;
            };
            if token.is_symbol('(') {
                depth += 1;
            } else if token.is_symbol(')') {
                depth = depth.saturating_sub(1);
            } else if token.is_symbol(',') && depth == 0 {
                parts.push(start..index);
                start = index + 1;
            }
        }
        parts.push(start..range.end);
        parts
    }

    /// The expression of the tokens `range`.
    pub(super) fn expression(&self, range: Range<usize>) -> Result<SqlExpression, Failure> {
        parse_expression(self.sql, self.tokens, range, self.end)
    }

    /// The positive integer literal of at most 2^31 − 1 that the tokens `range` write.
    pub(super) fn count(&self, range: &Range<usize>, name: &str) -> Result<u32, Failure> {
        let token = (range.len() == 1)
            .then(|| self.tokens.get(range.start))
            .flatten()
            .filter(|token| token.kind == TokenKind::Number);
        token
            .and_then(|token| token.text(self.sql).parse::<u32>().ok())
            .filter(|value| (1..=i32::MAX.unsigned_abs()).contains(value))
            .ok_or_else(|| {
                outside_subset(
                    self.sql,
                    self.offset(range.start),
                    &format!("an argument of {name} that is not a positive integer literal"),
                )
            })
    }

    /// The function `name` called with the arguments `arguments`, and its expression
    /// arguments.
    fn function(
        &self,
        name: &str,
        arguments: &[Range<usize>],
        start: usize,
    ) -> Result<(WindowFunction, Vec<SqlExpression>), Failure> {
        let without = |function| (arguments.is_empty()).then_some((function, Vec::new()));
        let read = match (name, arguments) {
            ("ROW_NUMBER", _) => without(WindowFunction::RowNumber),
            ("RANK", _) => without(WindowFunction::Rank),
            ("DENSE_RANK", _) => without(WindowFunction::DenseRank),
            ("PERCENT_RANK", _) => without(WindowFunction::PercentRank),
            ("CUME_DIST", _) => without(WindowFunction::CumeDist),
            ("NTILE", [n]) => Some((WindowFunction::Ntile(self.count(n, name)?), Vec::new())),
            ("LAG" | "LEAD", [x, rest @ ..]) if rest.len() <= 2 => {
                let offset = match rest.first() {
                    Some(offset) => self.count(offset, name)?,
                    None => 1,
                };
                let function = if name == "LAG" {
                    WindowFunction::Lag(offset)
                } else {
                    WindowFunction::Lead(offset)
                };
                let mut expressions = vec![self.expression(x.clone())?];
                if let Some(default) = rest.get(1) {
                    expressions.push(self.expression(default.clone())?);
                }
                Some((function, expressions))
            }
            ("NTH_VALUE", [x, n]) => Some((
                WindowFunction::NthValue(self.count(n, name)?),
                vec![self.expression(x.clone())?],
            )),
            ("COUNT", [star]) if self.is_star(star) => {
                Some((WindowFunction::CountRows, Vec::new()))
            }
            (_, [x]) => match one_argument(name) {
                Some(function) => Some((function, vec![self.expression(x.clone())?])),
                None => None,
            },
            _ => None,
        };
        read.ok_or_else(|| {
            let construct = if is_window_function(name) {
                format!("{name} with {} arguments", arguments.len())
            } else {
                format!("the window function {name}")
            };
            outside_subset(self.sql, start, &construct)
        })
    }

    /// Whether the tokens `range` are `*`.
    fn is_star(&self, range: &Range<usize>) -> bool {
        range.len() == 1
            && self
                .tokens
                .get(range.start)
                .is_some_and(|token| token.is_symbol('*'))
    }
}

/// The function of SQN-6.1 named `name` that takes one expression argument.
fn one_argument(name: &str) -> Option<WindowFunction> {
    match name {
        "FIRST_VALUE" => Some(WindowFunction::FirstValue),
        "LAST_VALUE" => Some(WindowFunction::LastValue),
        "SUM" => Some(WindowFunction::Sum),
        "COUNT" => Some(WindowFunction::Count),
        "AVG" => Some(WindowFunction::Avg),
        "MIN" => Some(WindowFunction::Min),
        "MAX" => Some(WindowFunction::Max),
        _ => None,
    }
}

/// Whether SQN-6.1 lists the function `name`.
fn is_window_function(name: &str) -> bool {
    one_argument(name).is_some()
        || [
            "ROW_NUMBER",
            "RANK",
            "DENSE_RANK",
            "PERCENT_RANK",
            "CUME_DIST",
            "NTILE",
            "LAG",
            "LEAD",
            "NTH_VALUE",
        ]
        .contains(&name)
}
