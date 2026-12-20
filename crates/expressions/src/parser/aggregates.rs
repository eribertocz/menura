//! Aggregate calls of E0F-10.5, with their `FILTER (WHERE …)`, and the call forms E0F-9.4
//! allows on them.

use menura_model::expression::{
    AggregateCall, DistinctAggregate, Expression, PercentileFunction, SimpleAggregate,
    SortDirection,
};

use super::calls::{CallArguments, exactly};
use super::{Node, Parsed, Parser};
use crate::error::{ExpressionError, ExpressionErrorKind, Span};
use crate::lexer::Symbol;
use crate::vocabulary::{is_keyword, simple_aggregate, simple_aggregate_name};

impl Parser<'_> {
    /// An aggregate call named `word`, or `None` when `word` names no aggregate.
    pub(super) fn aggregate_call(&mut self, word: &str, start: Span) -> Parsed<Option<Node>> {
        let (call, mut parts) = if let Some(function) = percentile_function(word) {
            self.position += 2;
            self.percentile(function, start)?
        } else if let Some(function) = simple_aggregate(word) {
            self.position += 2;
            let arguments = self.call_arguments()?;
            let depth = arguments.depth;
            (self.simple_aggregate(function, arguments, start)?, depth)
        } else {
            return Ok(None);
        };
        if self.keyword_at(0, "WITHIN") && self.keyword_at(1, "GROUP") {
            return Err(self.error_here(ExpressionErrorKind::UnsupportedConstruct(
                "WITHIN GROUP outside PERCENTILE_CONT and PERCENTILE_DISC",
            )));
        }
        let filter = self.filter()?.map(|condition| {
            parts = parts.max(condition.depth);
            condition.expression
        });
        if self.keyword_at(0, "OVER") {
            let operands = aggregate_operands(call, filter);
            return self.windowed_call(start, operands, parts).map(Some);
        }
        Ok(Some(Node {
            depth: self.depth_over(parts)?,
            expression: Box::new(Expression::Aggregate { call, filter }),
        }))
    }

    /// `COUNT(*)`, `SUM(DISTINCT x)`, `COUNT(DISTINCT x)` or `FUNCTION(x)` (E0F-9.4).
    fn simple_aggregate(
        &self,
        function: SimpleAggregate,
        arguments: CallArguments,
        start: Span,
    ) -> Parsed<AggregateCall> {
        let span = start.to(self.previous_span());
        if arguments.star {
            if function == SimpleAggregate::Count {
                return Ok(AggregateCall::CountRows);
            }
            return Err(ExpressionError::new(
                ExpressionErrorKind::UnsupportedConstruct("* outside COUNT(*)"),
                span,
            ));
        }
        let [argument] = exactly(simple_aggregate_name(function), arguments.arguments, span)?;
        let argument = Box::new(argument);
        let Some(distinct_span) = arguments.distinct else {
            return Ok(AggregateCall::Simple { function, argument });
        };
        let function = distinct_aggregate(function).ok_or_else(|| {
            ExpressionError::new(
                ExpressionErrorKind::UnsupportedConstruct("DISTINCT outside SUM and COUNT"),
                distinct_span,
            )
        })?;
        Ok(AggregateCall::Distinct { function, argument })
    }

    /// `PERCENTILE_…(fraction) WITHIN GROUP (ORDER BY ordering [ASC | DESC] [NULLS FIRST |
    /// NULLS LAST])`, after its `(`, and the depth of its deeper part. `NULLS …` has no effect
    /// (E0F-10.5).
    fn percentile(
        &mut self,
        function: PercentileFunction,
        start: Span,
    ) -> Parsed<(AggregateCall, usize)> {
        let name = match function {
            PercentileFunction::Continuous => "PERCENTILE_CONT",
            PercentileFunction::Discrete => "PERCENTILE_DISC",
        };
        let (arguments, arguments_depth) = self.plain_arguments()?;
        let [fraction] = exactly(name, arguments, start.to(self.previous_span()))?;
        if !(self.keyword_at(0, "WITHIN") && self.keyword_at(1, "GROUP")) {
            return Err(self.error_here(ExpressionErrorKind::UnsupportedConstruct(
                "PERCENTILE_CONT and PERCENTILE_DISC without WITHIN GROUP",
            )));
        }
        self.position += 2;
        self.expect_symbol(Symbol::LeftParenthesis)?;
        let sort_start = self.next_span();
        let (mut items, items_depth) = self.sort_items()?;
        self.expect_symbol(Symbol::RightParenthesis)?;
        let (Some((ordering, direction)), true) = (items.pop(), items.is_empty()) else {
            return Err(ExpressionError::new(
                ExpressionErrorKind::UnsupportedConstruct(
                    "WITHIN GROUP with more than one sort item",
                ),
                sort_start.to(self.previous_span()),
            ));
        };
        let call = AggregateCall::Percentile {
            function,
            fraction: Box::new(fraction),
            ordering: Box::new(ordering),
            direction,
        };
        Ok((call, arguments_depth.max(items_depth)))
    }

    /// `ORDER BY item [, item …]`, each `expression [ASC | DESC] [NULLS FIRST | NULLS LAST]`
    /// and a part of the construct that holds it, and the depth of the deepest expression.
    pub(super) fn sort_items(&mut self) -> Parsed<(Vec<(Expression, SortDirection)>, usize)> {
        self.expect_keyword("ORDER")?;
        self.expect_keyword("BY")?;
        let mut items = Vec::new();
        let mut depth = 0;
        loop {
            let node = self.part(Self::expression)?;
            depth = depth.max(node.depth);
            items.push((*node.expression, self.sort_direction()));
            if !self.eat_symbol(Symbol::Comma) {
                return Ok((items, depth));
            }
        }
    }

    /// `[ASC | DESC] [NULLS FIRST | NULLS LAST]`; the `NULLS` clause is read and dropped.
    fn sort_direction(&mut self) -> SortDirection {
        let direction = if self.eat_keyword("DESC") {
            SortDirection::Descending
        } else {
            self.eat_keyword("ASC");
            SortDirection::Ascending
        };
        if self.keyword_at(0, "NULLS")
            && (self.keyword_at(1, "FIRST") || self.keyword_at(1, "LAST"))
        {
            self.position += 2;
        }
        direction
    }

    /// An optional `FILTER (WHERE condition)`, the condition a part of the call.
    pub(super) fn filter(&mut self) -> Parsed<Option<Node>> {
        if !(self.keyword_at(0, "FILTER") && self.symbol_at(1, Symbol::LeftParenthesis)) {
            return Ok(None);
        }
        self.position += 2;
        self.expect_keyword("WHERE")?;
        let condition = self.part(Self::expression)?;
        self.expect_symbol(Symbol::RightParenthesis)?;
        Ok(Some(condition))
    }
}

/// The expressions an aggregate call reads, in written order: its arguments, then its
/// `FILTER (WHERE …)` condition. The aggregate itself is not one of them: with `OVER` it is a
/// windowed call, not an aggregate (E0F-2.4).
fn aggregate_operands(call: AggregateCall, filter: Option<Box<Expression>>) -> Vec<Expression> {
    let mut operands = match call {
        AggregateCall::CountRows => Vec::new(),
        AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
            vec![*argument]
        }
        AggregateCall::Percentile {
            fraction, ordering, ..
        } => vec![*fraction, *ordering],
    };
    operands.extend(filter.map(|condition| *condition));
    operands
}

fn percentile_function(word: &str) -> Option<PercentileFunction> {
    if is_keyword(word, "PERCENTILE_CONT") {
        Some(PercentileFunction::Continuous)
    } else if is_keyword(word, "PERCENTILE_DISC") {
        Some(PercentileFunction::Discrete)
    } else {
        None
    }
}

fn distinct_aggregate(function: SimpleAggregate) -> Option<DistinctAggregate> {
    match function {
        SimpleAggregate::Sum => Some(DistinctAggregate::Sum),
        SimpleAggregate::Count => Some(DistinctAggregate::Count),
        _ => None,
    }
}
