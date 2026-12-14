//! Function calls: dispatch by name, the plain scalar functions of E0F-10, `AGG(metric)`,
//! `USER_ATTRIBUTE('name')`, and the detection of calls outside the subset and of windowed
//! calls (E0F-2.4, E0F-2.6, E0F-9.4).

use menura_model::expression::Expression;

use super::{Node, Parsed, Parser};
use crate::error::{ExpressionError, ExpressionErrorKind, Span};
use crate::lexer::{Symbol, TokenKind};
use crate::vocabulary::{Arity, is_keyword, scalar_function, scalar_function_name};

/// The arguments of a call as the grammar reads them, before E0F-9.4 checks the form.
pub(super) struct CallArguments {
    /// `(*)`.
    pub(super) star: bool,
    /// Where `DISTINCT` was written, if it was.
    pub(super) distinct: Option<Span>,
    /// The arguments, in order.
    pub(super) arguments: Vec<Expression>,
    /// The depth of the deepest argument, `*` included; 0 without arguments.
    pub(super) depth: usize,
}

impl Parser<'_> {
    /// A call `word(…)`; the next token is `word` and the one after it is `(`.
    ///
    /// A windowed call's operands are the call itself, at the depth of its arguments: `OVER`
    /// adds no level of its own (E0F-2.2).
    pub(super) fn call(&mut self, word: &str) -> Parsed<Node> {
        let start = self.next_span();
        let (expression, parts) = if is_keyword(word, "AGG") {
            (self.metric_aggregate()?, 1)
        } else if is_keyword(word, "USER_ATTRIBUTE") {
            (self.user_attribute()?, 1)
        } else if let Some(call) = self.date_call(word, start)? {
            call
        } else if let Some((function, arity)) = scalar_function(word) {
            self.position += 2;
            let (arguments, depth) = self.plain_arguments()?;
            check_arity(
                scalar_function_name(function),
                arity,
                arguments.len(),
                start.to(self.previous_span()),
            )?;
            let call = Expression::Function {
                function,
                arguments,
            };
            (call, depth)
        } else if let Some(aggregate) = self.aggregate_call(word, start)? {
            return Ok(aggregate);
        } else {
            return self.unsupported_call(start);
        };
        if self.keyword_at(0, "OVER") {
            return self.windowed_call(start, vec![expression], parts);
        }
        self.reject_aggregate_clauses()?;
        Ok(Node {
            depth: self.depth_over(parts)?,
            expression: Box::new(expression),
        })
    }

    /// The arguments after `(`, through the closing `)`: `*`, or an optional `DISTINCT` and
    /// zero or more expressions.
    pub(super) fn call_arguments(&mut self) -> Parsed<CallArguments> {
        let mut arguments = CallArguments {
            star: false,
            distinct: None,
            arguments: Vec::new(),
            depth: 0,
        };
        if self.symbol_at(0, Symbol::Star) && self.symbol_at(1, Symbol::RightParenthesis) {
            self.position += 2;
            arguments.star = true;
            arguments.depth = 1;
            return Ok(arguments);
        }
        if self.keyword_at(0, "DISTINCT") {
            arguments.distinct = Some(self.next_span());
            self.position += 1;
        }
        if !(arguments.distinct.is_none() && self.symbol_at(0, Symbol::RightParenthesis)) {
            (arguments.arguments, arguments.depth) = self.expression_list()?;
        }
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(arguments)
    }

    /// The arguments of a function that takes neither `*` nor `DISTINCT` (E0F-9.4), and the
    /// depth of the deepest.
    pub(super) fn plain_arguments(&mut self) -> Parsed<(Vec<Expression>, usize)> {
        let start = self.next_span();
        let arguments = self.call_arguments()?;
        if arguments.star {
            return Err(ExpressionError::new(
                ExpressionErrorKind::UnsupportedConstruct("* outside COUNT(*)"),
                start,
            ));
        }
        if let Some(span) = arguments.distinct {
            return Err(ExpressionError::new(
                ExpressionErrorKind::UnsupportedConstruct("DISTINCT outside SUM and COUNT"),
                span,
            ));
        }
        Ok((arguments.arguments, arguments.depth))
    }

    /// After a call that is not an aggregate and has no `OVER`: `FILTER` or `WITHIN GROUP` is
    /// outside the subset (E0F-9.4).
    fn reject_aggregate_clauses(&self) -> Parsed<()> {
        let clause = (self.keyword_at(0, "FILTER") && self.symbol_at(1, Symbol::LeftParenthesis))
            || (self.keyword_at(0, "WITHIN") && self.keyword_at(1, "GROUP"));
        if clause {
            return Err(self.error_here(ExpressionErrorKind::UnsupportedConstruct(
                "FILTER and WITHIN GROUP on a function that is not an aggregate of E0F-10.5",
            )));
        }
        Ok(())
    }

    /// `AGG(metric)`.
    fn metric_aggregate(&mut self) -> Parsed<Expression> {
        self.position += 2;
        let reference = self.part(Self::reference)?;
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(Expression::MetricAggregate(reference))
    }

    /// `USER_ATTRIBUTE('name')`: the argument must be a text literal.
    fn user_attribute(&mut self) -> Parsed<Expression> {
        self.position += 2;
        let Some(TokenKind::Text(name)) = self.peek_kind_at(0).cloned() else {
            return Err(self.error_here(ExpressionErrorKind::UnsupportedConstruct(
                "USER_ATTRIBUTE with an argument that is not a text literal",
            )));
        };
        self.position += 1;
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(Expression::UserAttribute(name))
    }

    /// A call of a function outside the subset, whose name is the next token.
    ///
    /// The call is read with the grammar's generic call form first (E0F-9.1), so a text the
    /// grammar rejects stays `E0F-01`: the arguments (with `*`, `DISTINCT`, or the `x AS type`
    /// of `TRY_CAST`), then an optional `WITHIN GROUP (ORDER BY …)` and `FILTER (WHERE …)`. An
    /// `OVER (…)` after them makes it a windowed call (E0F-2.4), unless a call form E0F-9.4
    /// rejects comes first: `OVER` exempts only itself, so that form stays `E0F-02`. Without
    /// `OVER` the call is `E0F-02`.
    fn unsupported_call(&mut self, start: Span) -> Parsed<Node> {
        let call = self.generic_call(start)?;
        if self.keyword_at(0, "OVER") {
            return match call.rejected_form {
                Some(error) => Err(error),
                None => self.windowed_call(start, call.operands, call.depth),
            };
        }
        let name = self.text[start.start..start.end].to_owned();
        Err(ExpressionError::new(
            ExpressionErrorKind::UnsupportedFunction(name),
            start,
        ))
    }

    /// Reads a call in the grammar's generic form.
    fn generic_call(&mut self, start: Span) -> Parsed<GenericCall> {
        let is_try_cast = self.text[start.start..start.end].eq_ignore_ascii_case("TRY_CAST");
        self.position += 2;
        let mut call = GenericCall {
            operands: Vec::new(),
            rejected_form: None,
            depth: 0,
        };
        if is_try_cast {
            let operand = self.part(Self::expression)?;
            call.depth = operand.depth;
            call.operands.push(*operand.expression);
            self.expect_keyword("AS")?;
            self.type_name()?;
            self.expect_symbol(Symbol::RightParenthesis)?;
        } else {
            let arguments = self.call_arguments()?;
            if arguments.star {
                call.reject(UNSUPPORTED_STAR, start);
            }
            if let Some(span) = arguments.distinct {
                call.reject(UNSUPPORTED_DISTINCT, span);
            }
            call.depth = arguments.depth;
            call.operands.extend(arguments.arguments);
        }
        if self.keyword_at(0, "WITHIN") && self.keyword_at(1, "GROUP") {
            call.reject(UNSUPPORTED_WITHIN_GROUP, self.next_span());
            self.position += 2;
            self.expect_symbol(Symbol::LeftParenthesis)?;
            let (items, depth) = self.sort_items()?;
            call.depth = call.depth.max(depth);
            call.operands
                .extend(items.into_iter().map(|(expression, _)| expression));
            self.expect_symbol(Symbol::RightParenthesis)?;
        }
        if self.keyword_at(0, "FILTER") && self.symbol_at(1, Symbol::LeftParenthesis) {
            call.reject(UNSUPPORTED_FILTER, self.next_span());
        }
        if let Some(condition) = self.filter()? {
            call.depth = call.depth.max(condition.depth);
            call.operands.push(*condition.expression);
        }
        Ok(call)
    }

    /// A type name with optional parameters, as the grammar reads it: a word, then an optional
    /// `(` list of integers `)`.
    fn type_name(&mut self) -> Parsed<()> {
        if !matches!(self.peek_kind_at(0), Some(TokenKind::Word(_))) {
            return Err(self.unexpected("a type"));
        }
        self.position += 1;
        if self.eat_symbol(Symbol::LeftParenthesis) {
            self.expression_list()?;
            self.expect_symbol(Symbol::RightParenthesis)?;
        }
        Ok(())
    }
}

/// A call read in the grammar's generic form.
struct GenericCall {
    /// The expressions it holds, in written order.
    operands: Vec<Expression>,
    /// The first call form E0F-9.4 rejects on a function outside E0F-10, from left to right.
    rejected_form: Option<ExpressionError>,
    /// The depth of the deepest operand; 0 without operands.
    depth: usize,
}

impl GenericCall {
    /// Records `construct` at `span`, unless an earlier form is already recorded.
    fn reject(&mut self, construct: &'static str, span: Span) {
        self.rejected_form.get_or_insert_with(|| {
            ExpressionError::new(ExpressionErrorKind::UnsupportedConstruct(construct), span)
        });
    }
}

const UNSUPPORTED_STAR: &str = "* outside COUNT(*)";
const UNSUPPORTED_DISTINCT: &str = "DISTINCT outside SUM and COUNT";
const UNSUPPORTED_WITHIN_GROUP: &str = "WITHIN GROUP outside PERCENTILE_CONT and PERCENTILE_DISC";
const UNSUPPORTED_FILTER: &str = "FILTER on a function that is not an aggregate of E0F-10.5";

/// `E0F-02` when a function of E0F-10 gets a number of arguments it does not take.
pub(super) fn check_arity(
    function: &'static str,
    arity: Arity,
    found: usize,
    span: Span,
) -> Parsed<()> {
    if arity.accepts(found) {
        Ok(())
    } else {
        Err(ExpressionError::new(
            ExpressionErrorKind::WrongArgumentCount { function, found },
            span,
        ))
    }
}

/// The arguments of a function that takes exactly `N` of them; `E0F-02` otherwise.
pub(super) fn exactly<const N: usize>(
    function: &'static str,
    arguments: Vec<Expression>,
    span: Span,
) -> Parsed<[Expression; N]> {
    let found = arguments.len();
    <[Expression; N]>::try_from(arguments).map_err(|_| {
        ExpressionError::new(
            ExpressionErrorKind::WrongArgumentCount { function, found },
            span,
        )
    })
}
