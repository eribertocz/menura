//! Calls and references read with [`super::Reading::Grammar`] ([`crate::check_grammar`]): as the
//! grammar reads them, without the checks of the subset (E0F-2.2), so that reading goes on
//! after a construct outside it.
//!
//! The grammar reads every call in its generic form, except the forms with a syntax of their
//! own: `AGG(metric)`, `EXTRACT(part FROM x)` and `POSITION(a IN s)`. A windowed call is still
//! an error (E0F-2.4), where its `OVER` clause ends. A node read here holds no meaningful tree:
//! only its depth counts.

use menura_model::expression::{Expression, Literal};

use super::calls::GenericCall;
use super::{Node, Parsed, Parser};
use crate::error::Span;
use crate::lexer::{Symbol, TokenKind};
use crate::vocabulary::is_keyword;

impl Parser<'_> {
    /// A call `word(…)` with its trailing clauses; the next token is `word` and the one after
    /// it is `(`.
    pub(super) fn grammar_call(&mut self, word: &str) -> Parsed<Node> {
        let start = self.next_span();
        let mut call = if is_keyword(word, "AGG") {
            self.position += 2;
            let metric = self.part(Self::grammar_reference)?;
            self.expect_symbol(Symbol::RightParenthesis)?;
            GenericCall::of(vec![*metric.expression], metric.depth)
        } else if is_keyword(word, "EXTRACT") {
            self.grammar_extract()?
        } else if is_keyword(word, "POSITION") {
            let (expression, depth) = self.position_call()?;
            GenericCall::of(vec![*expression], depth)
        } else {
            self.position += 1;
            return self.finish_grammar_call(start, None);
        };
        self.trailing_clauses(&mut call)?;
        self.finish_grammar_call(start, Some(call))
    }

    /// A reference of one or more parts, or a call whose name is such a reference.
    pub(super) fn grammar_reference(&mut self) -> Parsed<Node> {
        let start = self.next_span();
        self.identifier()?;
        while self.eat_symbol(Symbol::Period) {
            self.identifier()?;
        }
        if self.symbol_at(0, Symbol::LeftParenthesis) {
            let name = start.to(self.previous_span());
            return self.finish_grammar_call(name, None);
        }
        Ok(placeholder(1))
    }

    /// `EXTRACT(part FROM operand)`, with any word as the part.
    fn grammar_extract(&mut self) -> Parsed<GenericCall> {
        self.position += 2;
        if !matches!(self.peek_kind_at(0), Some(TokenKind::Word(_))) {
            return Err(self.unexpected("a date part"));
        }
        self.position += 1;
        self.expect_keyword("FROM")?;
        let operand = self.part(Self::expression)?;
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(GenericCall::of(vec![*operand.expression], operand.depth))
    }

    /// The call named at `start`: `call` when its arguments and trailing clauses are read,
    /// otherwise read in the generic form from its `(`; then its `OVER` clause if one follows.
    fn finish_grammar_call(&mut self, start: Span, call: Option<GenericCall>) -> Parsed<Node> {
        let call = match call {
            Some(call) => call,
            None => self.generic_call(start)?,
        };
        if self.keyword_at(0, "OVER") {
            return self.windowed_call(start, call.operands, call.depth);
        }
        Ok(placeholder(self.depth_over(call.depth)?))
    }
}

/// A node of depth `depth` whose tree is not used.
fn placeholder(depth: usize) -> Node {
    Node {
        expression: Box::new(Expression::Literal(Literal::Null)),
        depth,
    }
}
