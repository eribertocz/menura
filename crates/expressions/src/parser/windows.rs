//! The window clause `OVER (…)` of the grammar (`overClause` of `OssieExpression.g4`).
//!
//! Window functions are not part of version 1 (E0F-2.4). The clause is read so that the grammar
//! decides first (E0F-9.1): a clause it rejects is `E0F-01`, and one it accepts makes the call
//! a windowed call. In a query filter the call is recorded and parsing goes on (E1-3.2); in
//! every other place it is an error.

use menura_model::expression::{Expression, Literal, ScalarFunction};

use super::{Node, Parsed, Parser};
use crate::error::{ExpressionError, ExpressionErrorKind, Span};
use crate::lexer::Symbol;
use crate::windowed::WindowedCall;

impl Parser<'_> {
    /// A call starting at `start` that reads `operands`, whose deepest is `parts` deep, and
    /// whose next token is `OVER`. Its depth is one more than its deepest operand or
    /// expression of the clause.
    ///
    /// The clause's syntax error if it has one. Otherwise, in a query filter, the call is
    /// recorded and stands in the tree as `COALESCE(NULL, operands…)`, where the operands are
    /// followed by the clause's expressions: a node that reads what the call reads, in written
    /// order. Elsewhere it is [`ExpressionErrorKind::WindowFunction`] over the call and its
    /// clause.
    pub(super) fn windowed_call(
        &mut self,
        start: Span,
        mut operands: Vec<Expression>,
        parts: usize,
    ) -> Parsed<Node> {
        let (clause, clause_depth) = self.over_clause()?;
        operands.extend(clause);
        let span = start.to(self.previous_span());
        let depth = self.depth_over(parts.max(clause_depth))?;
        match self.windowed_calls.as_mut() {
            Some(calls) => {
                calls.push(WindowedCall { span });
                Ok(Node {
                    expression: Box::new(Expression::Function {
                        function: ScalarFunction::Coalesce,
                        arguments: std::iter::once(Expression::Literal(Literal::Null))
                            .chain(operands)
                            .collect(),
                    }),
                    depth,
                })
            }
            None => Err(ExpressionError::new(
                ExpressionErrorKind::WindowFunction,
                span,
            )),
        }
    }

    /// `OVER ( [PARTITION BY expr, …] [ORDER BY sortItem, …] [frameClause] )`, and the
    /// expressions it holds, in written order, each a part of the call, and the depth of the
    /// deepest.
    fn over_clause(&mut self) -> Parsed<(Vec<Expression>, usize)> {
        self.expect_keyword("OVER")?;
        self.expect_symbol(Symbol::LeftParenthesis)?;
        let mut expressions = Vec::new();
        let mut depth = 0;
        if self.eat_keyword("PARTITION") {
            self.expect_keyword("BY")?;
            let (list, list_depth) = self.expression_list()?;
            expressions.extend(list);
            depth = list_depth;
        }
        if self.keyword_at(0, "ORDER") {
            let (items, items_depth) = self.sort_items()?;
            expressions.extend(items.into_iter().map(|(expression, _)| expression));
            depth = depth.max(items_depth);
        }
        if self.eat_keyword("ROWS") || self.eat_keyword("RANGE") {
            for offset in self.frame_extent()? {
                depth = depth.max(offset.depth);
                expressions.push(*offset.expression);
            }
        }
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok((expressions, depth))
    }

    /// After `ROWS` or `RANGE`: `BETWEEN frameBound AND frameBound`, or one `frameBound`; the
    /// offsets it holds.
    fn frame_extent(&mut self) -> Parsed<Vec<Node>> {
        let mut offsets = Vec::new();
        if self.eat_keyword("BETWEEN") {
            offsets.extend(self.frame_bound()?);
            self.expect_keyword("AND")?;
        }
        offsets.extend(self.frame_bound()?);
        Ok(offsets)
    }

    /// `UNBOUNDED PRECEDING`, `UNBOUNDED FOLLOWING`, `CURRENT ROW`, or `expr PRECEDING` /
    /// `expr FOLLOWING`; the offset `expr`, if written.
    ///
    /// The offset is read at the level of `+` and `-`, so the `AND` of `BETWEEN … AND …` is
    /// never taken as part of it.
    fn frame_bound(&mut self) -> Parsed<Option<Node>> {
        if self.eat_keyword("CURRENT") {
            self.expect_keyword("ROW")?;
            return Ok(None);
        }
        let offset = if self.eat_keyword("UNBOUNDED") {
            None
        } else {
            Some(self.part(Self::additive)?)
        };
        if self.eat_keyword("PRECEDING") || self.eat_keyword("FOLLOWING") {
            Ok(offset)
        } else {
            Err(self.unexpected("PRECEDING or FOLLOWING"))
        }
    }
}
