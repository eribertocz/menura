//! Recursive-descent parser from tokens to the normalized tree (E0F-2.2, E0H-1.3).
//!
//! Normalization happens by construction: the lexer drops whitespace and comments, keywords are
//! matched without regard to ASCII case, and parentheses produce no node.
//!
//! Every step returns the depth of the syntax tree it read (E0F-2.2), parentheses included, so
//! the bound is checked exactly where each construct ends. Recursion is guarded as well: a part
//! of a construct is read only while the constructs already open leave room for it, so no
//! input can nest the parser deeper than the bound.

mod aggregates;
mod calls;
mod dates;
mod grammar;
mod literals;
mod operators;
mod primary;
mod windows;

use menura_model::expression::{Expression, Identifier};

use crate::error::{ExpressionError, ExpressionErrorKind, Span};
use crate::lexer::{Symbol, Token, TokenKind, tokenize};
use crate::vocabulary::{is_keyword, is_reserved};
use crate::windowed::{FilterExpression, WindowedCall};

/// The result of one parsing step.
type Parsed<T> = Result<T, ExpressionError>;

/// The deepest syntax tree an expression may have (E0F-2.2).
const MAXIMUM_DEPTH: usize = 256;

/// An expression read from the text, with the depth of its syntax tree (E0F-2.2).
///
/// The tree is boxed, so that results stay small (see [`crate::ExpressionError`]).
struct Node {
    expression: Box<Expression>,
    depth: usize,
}

impl Node {
    /// A literal, a reference or another construct without parts: depth 1.
    fn leaf(expression: Expression) -> Node {
        Node {
            expression: Box::new(expression),
            depth: 1,
        }
    }
}

/// Parses `ANSI_SQL` expression text into its normalized tree.
///
/// # Errors
///
/// Returns the first problem from left to right (E0F-9.1): `E0F-01` when the grammar rejects
/// the text, `E0F-02` when it accepts a construct outside the subset (E0F-2.2, E0F-2.6),
/// including window functions (E0F-2.4, [`ExpressionErrorKind::WindowFunction`]).
///
/// # Examples
///
/// ```
/// use menura_expressions::{ExpressionCode, parse};
/// assert!(parse("COALESCE(orders.discount, 0)").is_ok());
/// assert_eq!(parse("RANDOM()").unwrap_err().code(), ExpressionCode::OutsideSubset);
/// assert_eq!(parse("SUM(").unwrap_err().code(), ExpressionCode::Unparsable);
/// ```
pub fn parse(text: &str) -> Result<Expression, ExpressionError> {
    Parser::new(text, None).whole_text()
}

/// Reads `text` with the grammar (E0F-2.1), the depth bound of E0F-2.2 and the exclusion of
/// window functions (E0F-2.4) only: any other construct outside the subset is read as the
/// grammar reads it, and reading goes on, so that a later problem of the grammar, of depth or
/// a window function is still found.
///
/// # Errors
///
/// The first problem from left to right (E0F-9.1): `E0F-01` when the grammar rejects the
/// text, `E0F-02` when its syntax tree passes the bound ([`ExpressionErrorKind::TooDeep`]) or
/// at a windowed call ([`ExpressionErrorKind::WindowFunction`]).
///
/// # Examples
///
/// ```
/// use menura_expressions::{ExpressionCode, ExpressionErrorKind, check_grammar};
/// assert!(check_grammar("RANDOM() + 1").is_ok());
/// assert_eq!(check_grammar("RANDOM() + 1 1").unwrap_err().code(), ExpressionCode::Unparsable);
/// let window = check_grammar("RANDOM() + SUM(1) OVER ()").unwrap_err();
/// assert_eq!(window.kind(), &ExpressionErrorKind::WindowFunction);
/// ```
pub fn check_grammar(text: &str) -> Result<(), ExpressionError> {
    let mut parser = Parser::new(text, None);
    parser.reading = Reading::Grammar;
    parser.whole_text().map(drop)
}

/// Parses the text of a query filter (E1-3.2): as [`parse`], except that a windowed call (a
/// call with `OVER`) is not an error of the language (E0F-2.4). Each one is recorded in
/// [`FilterExpression::windowed_calls`], and parsing goes on, so that a later problem of the
/// text is still found.
///
/// # Errors
///
/// The first problem from left to right (E0F-9.1): `E0F-01` when the grammar rejects the text,
/// `E0F-02` when it accepts a construct outside the subset other than a windowed call.
///
/// # Examples
///
/// ```
/// use menura_expressions::{ExpressionCode, parse_filter};
/// let filter = parse_filter("ROW_NUMBER() OVER (ORDER BY orders.amount) = 1").unwrap();
/// assert_eq!(filter.windowed_calls.len(), 1);
/// let error = parse_filter("ROW_NUMBER() OVER () = 1 AND RANDOM() > 0").unwrap_err();
/// assert_eq!(error.code(), ExpressionCode::OutsideSubset);
/// ```
pub fn parse_filter(text: &str) -> Result<FilterExpression, ExpressionError> {
    let mut parser = Parser::new(text, Some(Vec::new()));
    let expression = parser.whole_text()?;
    Ok(FilterExpression {
        expression,
        windowed_calls: parser.windowed_calls.unwrap_or_default(),
    })
}

/// Parses `ANSI_SQL` expression text as [`parse`] does, and returns with the tree the span of
/// each of its located literals in the text, in written order: the order of
/// [`located_literals`](crate::located_literals), so that a problem located at a literal can be
/// located in the text (E0F-3.1).
///
/// # Errors
///
/// The errors of [`parse`].
///
/// # Examples
///
/// ```
/// use menura_expressions::{Span, parse_with_literal_spans};
/// let (_, spans) = parse_with_literal_spans("a > 10 AND b < 2.5").unwrap();
/// assert_eq!(spans, [Span { start: 4, end: 6 }, Span { start: 15, end: 18 }]);
/// ```
pub fn parse_with_literal_spans(text: &str) -> Result<(Expression, Vec<Span>), ExpressionError> {
    let mut parser = Parser::new(text, None);
    let expression = parser.whole_text()?;
    Ok((expression, parser.literal_spans))
}

/// The parser's state: the tokens, the index of the next one, the constructs open around it,
/// and, in a query filter, the windowed calls read so far.
struct Parser<'text> {
    text: &'text str,
    tokens: Vec<Token>,
    position: usize,
    /// The constructs known to enclose the next token: a lower bound of its depth.
    open: usize,
    /// `Some` in a query filter, where a windowed call is recorded; `None` where it is an
    /// error.
    windowed_calls: Option<Vec<WindowedCall>>,
    /// Whether the constructs outside the subset are rejected or only read.
    reading: Reading,
    /// The spans of the located literals read so far, in written order: the number literals
    /// and the patterns of `REGEXP_LIKE` (E0F-3.1, E0F-12.4).
    literal_spans: Vec<Span>,
    /// The span of the last text literal read, which is a pattern when it ends a
    /// `REGEXP_LIKE` call.
    last_text_span: Option<Span>,
}

/// What the parser checks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// The grammar, the depth bound and the subset (E0F-2.2).
    Subset,
    /// The grammar and the depth bound only ([`check_grammar`]).
    Grammar,
}

impl<'text> Parser<'text> {
    fn new(text: &'text str, windowed_calls: Option<Vec<WindowedCall>>) -> Self {
        Parser {
            text,
            tokens: tokenize(text),
            position: 0,
            open: 0,
            windowed_calls,
            reading: Reading::Subset,
            literal_spans: Vec::new(),
            last_text_span: None,
        }
    }

    /// One expression that spans the whole text.
    fn whole_text(&mut self) -> Parsed<Expression> {
        let node = self.expression()?;
        if self.peek().is_some() {
            return Err(self.unexpected("an operator or the end of the expression"));
        }
        Ok(*node.expression)
    }

    /// Reads a part of a construct with `read`, one level deeper.
    ///
    /// # Errors
    ///
    /// `E0F-02` before reading when the part cannot fit: the open constructs, the construct
    /// itself and a leaf of the part already pass the bound.
    fn part<T>(&mut self, read: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        if self.open.saturating_add(2) > MAXIMUM_DEPTH {
            return Err(too_deep(self.next_span()));
        }
        self.open = self.open.saturating_add(1);
        let result = read(self);
        self.open = self.open.saturating_sub(1);
        result
    }

    /// The depth of a construct whose deepest direct part has depth `parts`.
    ///
    /// # Errors
    ///
    /// `E0F-02` when the construct, with the constructs open around it, passes the bound; it
    /// is located at the token just read, where reading stops.
    fn depth_over(&self, parts: usize) -> Parsed<usize> {
        let depth = parts.saturating_add(1);
        if self.open.saturating_add(depth) > MAXIMUM_DEPTH {
            return Err(too_deep(self.previous_span()));
        }
        Ok(depth)
    }

    /// `node` as a construct of its own, such as a parenthesized expression.
    fn wrapped(&self, node: Node) -> Parsed<Node> {
        Ok(Node {
            depth: self.depth_over(node.depth)?,
            expression: node.expression,
        })
    }
}

impl Parser<'_> {
    /// Moves past `count` tokens. The position only indexes the token list through `get`, so
    /// a position past its end reads as the end of the expression.
    fn advance(&mut self, count: usize) {
        self.position = self.position.saturating_add(count);
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn peek_kind_at(&self, offset: usize) -> Option<&TokenKind> {
        self.tokens
            .get(self.position.saturating_add(offset))
            .map(|token| &token.kind)
    }

    /// The span of the next token, or an empty span at the end of the text.
    fn next_span(&self) -> Span {
        self.peek().map_or(
            Span {
                start: self.text.len(),
                end: self.text.len(),
            },
            |token| token.span,
        )
    }

    /// The span of the token just consumed.
    fn previous_span(&self) -> Span {
        self.position
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .map_or(Span { start: 0, end: 0 }, |token| token.span)
    }

    fn symbol_at(&self, offset: usize, symbol: Symbol) -> bool {
        self.peek_kind_at(offset) == Some(&TokenKind::Symbol(symbol))
    }

    fn keyword_at(&self, offset: usize, keyword: &str) -> bool {
        matches!(self.peek_kind_at(offset), Some(TokenKind::Word(word)) if is_keyword(word, keyword))
    }

    fn eat_symbol(&mut self, symbol: Symbol) -> bool {
        let found = self.symbol_at(0, symbol);
        if found {
            self.advance(1);
        }
        found
    }

    fn eat_keyword(&mut self, keyword: &str) -> bool {
        let found = self.keyword_at(0, keyword);
        if found {
            self.advance(1);
        }
        found
    }

    fn expect_symbol(&mut self, symbol: Symbol) -> Parsed<()> {
        if self.eat_symbol(symbol) {
            Ok(())
        } else {
            Err(self.unexpected(symbol.text()))
        }
    }

    fn expect_keyword(&mut self, keyword: &'static str) -> Parsed<()> {
        if self.eat_keyword(keyword) {
            Ok(())
        } else {
            Err(self.unexpected(keyword))
        }
    }

    /// The error for the next token when the grammar expects `expected` there.
    ///
    /// A lexical error token reports itself.
    fn unexpected(&self, expected: &'static str) -> ExpressionError {
        let span = self.next_span();
        let kind = match self.peek().map(|token| &token.kind) {
            None => ExpressionErrorKind::UnexpectedEnd { expected },
            Some(TokenKind::Invalid(kind)) => kind.clone(),
            Some(_) => ExpressionErrorKind::UnexpectedToken {
                found: self.text[span.start..span.end].to_owned(),
                expected,
            },
        };
        ExpressionError::new(kind, span)
    }

    /// An error of `kind` at the next token.
    fn error_here(&self, kind: ExpressionErrorKind) -> ExpressionError {
        ExpressionError::new(kind, self.next_span())
    }

    /// A regular identifier that is not reserved, or a delimited identifier.
    fn identifier(&mut self) -> Parsed<Identifier> {
        let identifier = match self.peek_kind_at(0) {
            Some(TokenKind::Word(word)) if !is_reserved(word) => Identifier::regular(word),
            Some(TokenKind::QuotedIdentifier(text)) => Identifier::delimited(text),
            _ => None,
        };
        let identifier = identifier.ok_or_else(|| self.unexpected("an identifier"))?;
        self.advance(1);
        Ok(identifier)
    }
}

/// `E0F-02` for an expression that passes the depth bound where reading stops, at `span`.
fn too_deep(span: Span) -> ExpressionError {
    ExpressionError::new(
        ExpressionErrorKind::TooDeep {
            maximum: MAXIMUM_DEPTH,
        },
        span,
    )
}
