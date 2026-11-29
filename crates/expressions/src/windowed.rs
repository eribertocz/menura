//! The result of parsing a query filter, where a windowed call is not an error of the
//! expression language (E1-3.2, E0F-2.4).

use menura_model::expression::Expression;

use crate::error::Span;

/// A filter text parsed by [`crate::parse_filter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterExpression {
    /// The tree of the filter, with each windowed call replaced by the literal `NULL`.
    ///
    /// A filter with a windowed call is always rejected (`E_WINDOW_IN_WHERE`, E2-5 row 7), so
    /// this tree is read only by the checks that come before that row.
    pub expression: Expression,
    /// The windowed calls of the filter, in written order.
    pub windowed_calls: Vec<WindowedCall>,
}

/// A call with `OVER (…)` (E0F-2.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowedCall {
    /// The call and its window clause.
    pub span: Span,
    /// The expressions the call reads, in written order, then those of its window clause
    /// (`PARTITION BY` and `ORDER BY` items, frame offsets). The call reads the whole call for
    /// a function of the subset that is not an aggregate; the arguments and the
    /// `FILTER (WHERE …)` condition for an aggregate, which with `OVER` is not an aggregate;
    /// and the arguments, `WITHIN GROUP` items and `FILTER (WHERE …)` condition for a function
    /// outside the subset.
    pub operands: Vec<Expression>,
}
