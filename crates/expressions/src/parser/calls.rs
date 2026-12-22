//! Function calls: dispatch by name, the plain scalar functions of E0F-10, `AGG(metric)`,
//! `USER_ATTRIBUTE('name')`, and the detection of calls outside the subset and of windowed
//! calls (E0F-2.4, E0F-2.6, E0F-9.4).

use menura_model::expression::{Expression, Literal, ScalarFunction};

use super::{Node, Parsed, Parser, Reading};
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

impl CallArguments {
    /// `(*)`.
    fn star() -> CallArguments {
        CallArguments {
            star: true,
            distinct: None,
            arguments: Vec::new(),
            depth: 1,
        }
    }

    /// The arguments of a function that takes neither `*` nor `DISTINCT` (E0F-9.4), and the
    /// depth of the deepest; `start` is where they start.
    fn plain(self, start: Span) -> Parsed<(Vec<Expression>, usize)> {
        if self.star {
            return Err(ExpressionError::new(
                ExpressionErrorKind::UnsupportedConstruct("* outside COUNT(*)"),
                start,
            ));
        }
        if let Some(span) = self.distinct {
            return Err(ExpressionError::new(
                ExpressionErrorKind::UnsupportedConstruct("DISTINCT outside SUM and COUNT"),
                span,
            ));
        }
        Ok((self.arguments, self.depth))
    }
}

/// The call of `function` with `arguments`, written at `span`; `E0F-02` when `function` does
/// not take that many arguments.
fn function_call(
    function: ScalarFunction,
    arity: Arity,
    arguments: Vec<Expression>,
    span: Span,
) -> Parsed<Box<Expression>> {
    check_arity(scalar_function_name(function), arity, arguments.len(), span)?;
    Ok(Box::new(Expression::Function {
        function,
        arguments,
    }))
}

impl Parser<'_> {
    /// A call `word(…)`; the next token is `word` and the one after it is `(`.
    ///
    /// A windowed call's operands are the call itself, at the depth of its arguments: `OVER`
    /// adds no level of its own (E0F-2.2).
    ///
    /// The steps on the way to the arguments hold no tree by value, so that each level of
    /// nested calls takes little stack.
    pub(super) fn call(&mut self, word: &str) -> Parsed<Node> {
        if self.reading == Reading::Grammar {
            return self.grammar_call(word);
        }
        let start = self.next_span();
        match self.plain_call(word, start)? {
            Some(call) => self.finish_plain_call(start, call),
            None => self.other_call(word, start),
        }
    }

    /// The call read by [`Self::plain_call`], with its `OVER` clause if one follows.
    fn finish_plain_call(&mut self, start: Span, call: (Box<Expression>, usize)) -> Parsed<Node> {
        let (expression, parts) = call;
        if self.keyword_at(0, "OVER") {
            return self.windowed_call(start, vec![*expression], parts);
        }
        self.reject_aggregate_clauses()?;
        Ok(Node {
            depth: self.depth_over(parts)?,
            expression,
        })
    }

    /// An aggregate call, or a call of a function outside the subset.
    fn other_call(&mut self, word: &str, start: Span) -> Parsed<Node> {
        if let Some(aggregate) = self.aggregate_call(word, start)? {
            return Ok(aggregate);
        }
        self.unsupported_call(start)
    }

    /// A call of E0F-10 that is not an aggregate (`AGG`, `USER_ATTRIBUTE`, a call with its own
    /// form, a scalar function), with the depth of its deepest argument; `None` when `word`
    /// names none.
    fn plain_call(&mut self, word: &str, start: Span) -> Parsed<Option<(Box<Expression>, usize)>> {
        if is_keyword(word, "AGG") {
            return self.metric_aggregate().map(|call| Some((call, 1)));
        }
        if is_keyword(word, "USER_ATTRIBUTE") {
            return self.user_attribute().map(|call| Some((call, 1)));
        }
        if let Some(call) = self.date_call(word, start)? {
            return Ok(Some(call));
        }
        self.scalar_call(word, start)
    }

    /// A call of the scalar function named `word` starting at `start`, whose `(` is next but
    /// one; `None` when `word` names none.
    fn scalar_call(&mut self, word: &str, start: Span) -> Parsed<Option<(Box<Expression>, usize)>> {
        let Some((function, arity)) = scalar_function(word) else {
            return Ok(None);
        };
        self.position += 2;
        let (arguments, depth) = self.plain_arguments()?;
        self.locate_pattern(function, &arguments);
        let call = function_call(function, arity, arguments, start.to(self.previous_span()))?;
        Ok(Some((call, depth)))
    }

    /// Records where the pattern of a `REGEXP_LIKE` call is written, when it is a text literal:
    /// the last text literal read, since the pattern is the last argument (E0F-12.4).
    fn locate_pattern(&mut self, function: ScalarFunction, arguments: &[Expression]) {
        let literal_pattern = matches!(arguments, [_, Expression::Literal(Literal::Text(_))]);
        if function == ScalarFunction::RegexpLike && literal_pattern {
            self.literal_spans.extend(self.last_text_span);
        }
    }

    /// The arguments after `(`, through the closing `)`: `*`, or an optional `DISTINCT` and
    /// zero or more expressions.
    pub(super) fn call_arguments(&mut self) -> Parsed<CallArguments> {
        if self.symbol_at(0, Symbol::Star) && self.symbol_at(1, Symbol::RightParenthesis) {
            self.position += 2;
            return Ok(CallArguments::star());
        }
        let distinct = self.keyword_at(0, "DISTINCT").then(|| self.next_span());
        if distinct.is_some() {
            self.position += 1;
        }
        let (arguments, depth) =
            if distinct.is_none() && self.symbol_at(0, Symbol::RightParenthesis) {
                (Vec::new(), 0)
            } else {
                self.expression_list()?
            };
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(CallArguments {
            star: false,
            distinct,
            arguments,
            depth,
        })
    }

    /// The arguments of a function that takes neither `*` nor `DISTINCT` (E0F-9.4), and the
    /// depth of the deepest.
    ///
    /// They are read without [`CallArguments`], so that the frames that stay open while a
    /// nested argument is read are small (E0F-2.2).
    pub(super) fn plain_arguments(&mut self) -> Parsed<(Vec<Expression>, usize)> {
        let star = self.symbol_at(0, Symbol::Star) && self.symbol_at(1, Symbol::RightParenthesis);
        if star || self.keyword_at(0, "DISTINCT") {
            return self.rejected_arguments();
        }
        let arguments = if self.symbol_at(0, Symbol::RightParenthesis) {
            (Vec::new(), 0)
        } else {
            self.expression_list()?
        };
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(arguments)
    }

    /// Arguments that start with `*` or `DISTINCT`, which only some aggregates take (E0F-9.4).
    /// They are read first, so a text the grammar rejects after them stays `E0F-01`.
    fn rejected_arguments(&mut self) -> Parsed<(Vec<Expression>, usize)> {
        let start = self.next_span();
        self.call_arguments()?.plain(start)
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
    fn metric_aggregate(&mut self) -> Parsed<Box<Expression>> {
        self.position += 2;
        let reference = self.part(Self::reference)?;
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(Box::new(Expression::MetricAggregate(reference)))
    }

    /// `USER_ATTRIBUTE('name')`: the argument must be a text literal.
    fn user_attribute(&mut self) -> Parsed<Box<Expression>> {
        self.position += 2;
        let Some(TokenKind::Text(name)) = self.peek_kind_at(0).cloned() else {
            return Err(self.error_here(ExpressionErrorKind::UnsupportedConstruct(
                "USER_ATTRIBUTE with an argument that is not a text literal",
            )));
        };
        self.position += 1;
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(Box::new(Expression::UserAttribute(name)))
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
        self.position += 1;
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

    /// Reads a call in the grammar's generic form, from its `(`; its name, written at `start`,
    /// is already read.
    pub(super) fn generic_call(&mut self, start: Span) -> Parsed<GenericCall> {
        let is_try_cast = self.text[start.start..start.end].eq_ignore_ascii_case("TRY_CAST");
        self.expect_symbol(Symbol::LeftParenthesis)?;
        let mut call = GenericCall::of(Vec::new(), 0);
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
        self.trailing_clauses(&mut call)?;
        Ok(call)
    }

    /// The optional `WITHIN GROUP (ORDER BY …)` and `FILTER (WHERE …)` after the arguments of
    /// `call`, in the grammar's generic form.
    pub(super) fn trailing_clauses(&mut self, call: &mut GenericCall) -> Parsed<()> {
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
        Ok(())
    }

    /// A type name with optional parameters, as the grammar reads it: a word, then an optional
    /// `(` list of integers `)`.
    pub(super) fn type_name(&mut self) -> Parsed<()> {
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
pub(super) struct GenericCall {
    /// The expressions it holds, in written order.
    pub(super) operands: Vec<Expression>,
    /// The first call form E0F-9.4 rejects on a function outside E0F-10, from left to right.
    rejected_form: Option<ExpressionError>,
    /// The depth of the deepest operand; 0 without operands.
    pub(super) depth: usize,
}

impl GenericCall {
    /// A call that holds `operands`, the deepest `depth` deep, with no form rejected yet.
    pub(super) fn of(operands: Vec<Expression>, depth: usize) -> GenericCall {
        GenericCall {
            operands,
            rejected_form: None,
            depth,
        }
    }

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
