//! Rebuilds an expression tree with some of its nodes replaced.

use menura_model::expression::{AggregateCall, CaseBranch, Expression};

/// `expression` with every node for which `replace` gives a replacement replaced by it, the
/// others rebuilt from their rewritten subexpressions. `replace` sees each node before its
/// subexpressions, in written order, and a replaced node's subexpressions are not visited.
///
/// # Errors
///
/// The first error `replace` returns.
pub(crate) fn rewrite<Error>(
    expression: &Expression,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Expression, Error> {
    match replace(expression)? {
        Some(replaced) => Ok(replaced),
        None => rewrite_node(expression, replace),
    }
}

/// `expression` rebuilt from its rewritten subexpressions.
///
/// Each kind of node is rebuilt by a function of its own, so that each level of a nested
/// tree takes little stack (E0F-2.2).
fn rewrite_node<Error>(
    expression: &Expression,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Expression, Error> {
    match expression {
        Expression::Unary { .. }
        | Expression::Binary { .. }
        | Expression::IsNull { .. }
        | Expression::IsDistinctFrom { .. } => rewrite_operator(expression, replace),
        Expression::InList { .. } | Expression::Between { .. } | Expression::Like { .. } => {
            rewrite_test(expression, replace)
        }
        Expression::Cast { .. }
        | Expression::Extract { .. }
        | Expression::DateTrunc { .. }
        | Expression::DateAdd { .. }
        | Expression::DateDiff { .. } => rewrite_conversion(expression, replace),
        Expression::Case {
            operand,
            branches,
            otherwise,
        } => rewrite_case(operand.as_deref(), branches, otherwise.as_deref(), replace),
        Expression::Function {
            function,
            arguments,
        } => Ok(Expression::Function {
            function: *function,
            arguments: all(arguments, replace)?,
        }),
        Expression::Aggregate { call, filter } => {
            rewrite_aggregate(call, filter.as_deref(), replace)
        }
        // A leaf: a literal, a reference, `AGG(…)`, `USER_ATTRIBUTE(…)` or a current time.
        _ => Ok(expression.clone()),
    }
}

/// An operator node rewritten.
fn rewrite_operator<Error>(
    expression: &Expression,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Expression, Error> {
    Ok(match expression {
        Expression::Unary { operator, operand } => Expression::Unary {
            operator: *operator,
            operand: boxed(operand, replace)?,
        },
        Expression::Binary {
            operator,
            left,
            right,
        } => Expression::Binary {
            operator: *operator,
            left: boxed(left, replace)?,
            right: boxed(right, replace)?,
        },
        Expression::IsNull { operand, negated } => Expression::IsNull {
            operand: boxed(operand, replace)?,
            negated: *negated,
        },
        Expression::IsDistinctFrom {
            left,
            right,
            negated,
        } => Expression::IsDistinctFrom {
            left: boxed(left, replace)?,
            right: boxed(right, replace)?,
            negated: *negated,
        },
        _ => expression.clone(),
    })
}

/// A node that tests a value against a list, a range or a pattern, rewritten.
fn rewrite_test<Error>(
    expression: &Expression,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Expression, Error> {
    Ok(match expression {
        Expression::InList {
            operand,
            list,
            negated,
        } => Expression::InList {
            operand: boxed(operand, replace)?,
            list: all(list, replace)?,
            negated: *negated,
        },
        Expression::Between {
            operand,
            low,
            high,
            negated,
        } => Expression::Between {
            operand: boxed(operand, replace)?,
            low: boxed(low, replace)?,
            high: boxed(high, replace)?,
            negated: *negated,
        },
        Expression::Like {
            operand,
            pattern,
            case,
            negated,
        } => Expression::Like {
            operand: boxed(operand, replace)?,
            pattern: boxed(pattern, replace)?,
            case: *case,
            negated: *negated,
        },
        _ => expression.clone(),
    })
}

/// A cast or a date and time node, rewritten.
fn rewrite_conversion<Error>(
    expression: &Expression,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Expression, Error> {
    Ok(match expression {
        Expression::Cast { operand, target } => Expression::Cast {
            operand: boxed(operand, replace)?,
            target: *target,
        },
        Expression::Extract { part, operand } => Expression::Extract {
            part: *part,
            operand: boxed(operand, replace)?,
        },
        Expression::DateTrunc { unit, operand } => Expression::DateTrunc {
            unit: *unit,
            operand: boxed(operand, replace)?,
        },
        Expression::DateAdd {
            unit,
            amount,
            operand,
        } => Expression::DateAdd {
            unit: *unit,
            amount: boxed(amount, replace)?,
            operand: boxed(operand, replace)?,
        },
        Expression::DateDiff { unit, start, end } => Expression::DateDiff {
            unit: *unit,
            start: boxed(start, replace)?,
            end: boxed(end, replace)?,
        },
        _ => expression.clone(),
    })
}

/// An aggregate node, rewritten.
fn rewrite_aggregate<Error>(
    call: &AggregateCall,
    filter: Option<&Expression>,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Expression, Error> {
    let call = rewrite_call(call, replace)?;
    let filter = match filter {
        Some(filter) => Some(boxed(filter, replace)?),
        None => None,
    };
    Ok(Expression::Aggregate { call, filter })
}

fn boxed<Error>(
    expression: &Expression,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Box<Expression>, Error> {
    rewrite(expression, replace).map(Box::new)
}

fn all<Error>(
    expressions: &[Expression],
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Vec<Expression>, Error> {
    let mut rewritten = Vec::with_capacity(expressions.len());
    for expression in expressions {
        rewritten.push(rewrite(expression, replace)?);
    }
    Ok(rewritten)
}

fn rewrite_case<Error>(
    operand: Option<&Expression>,
    branches: &[CaseBranch],
    otherwise: Option<&Expression>,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<Expression, Error> {
    let operand = match operand {
        Some(operand) => Some(boxed(operand, replace)?),
        None => None,
    };
    let mut rewritten = Vec::with_capacity(branches.len());
    for branch in branches {
        let condition = rewrite(&branch.condition, replace)?;
        let result = rewrite(&branch.result, replace)?;
        rewritten.push(CaseBranch { condition, result });
    }
    let otherwise = match otherwise {
        Some(otherwise) => Some(boxed(otherwise, replace)?),
        None => None,
    };
    Ok(Expression::Case {
        operand,
        branches: rewritten,
        otherwise,
    })
}

/// `call` with its arguments rewritten.
pub(crate) fn rewrite_call<Error>(
    call: &AggregateCall,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>, Error>,
) -> Result<AggregateCall, Error> {
    Ok(match call {
        AggregateCall::CountRows => AggregateCall::CountRows,
        AggregateCall::Simple { function, argument } => AggregateCall::Simple {
            function: *function,
            argument: Box::new(rewrite(argument, replace)?),
        },
        AggregateCall::Distinct { function, argument } => AggregateCall::Distinct {
            function: *function,
            argument: Box::new(rewrite(argument, replace)?),
        },
        AggregateCall::Percentile {
            function,
            fraction,
            ordering,
            direction,
        } => AggregateCall::Percentile {
            function: *function,
            fraction: Box::new(rewrite(fraction, replace)?),
            ordering: Box::new(rewrite(ordering, replace)?),
            direction: *direction,
        },
    })
}
