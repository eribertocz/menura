use crate::expression::{
    AggregateCall, BinaryOperator, CaseBranch, CastTarget, DateUnit, DistinctAggregate, Expression,
    ExtractPart, Identifier, LikeCase, Literal, PercentileFunction, Reference, ScalarFunction,
    SimpleAggregate, SortDirection, UnaryOperator,
};

/// A distinct leaf, recognizable by its text.
fn leaf(text: &str) -> Expression {
    Expression::Literal(Literal::Text(text.to_owned()))
}

fn boxed(text: &str) -> Box<Expression> {
    Box::new(leaf(text))
}

fn texts(children: &[&Expression]) -> Vec<String> {
    children
        .iter()
        .map(|child| match child {
            Expression::Literal(Literal::Text(text)) => text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

fn reference() -> Reference {
    Reference {
        qualifier: None,
        name: Identifier::regular("amount").unwrap(),
    }
}

/// One node of every variant that is not an aggregate, with its children in written order.
fn non_aggregates() -> Vec<(Expression, Vec<&'static str>)> {
    let mut every = leaves();
    every.extend(one_operand());
    every.extend(two_operands());
    every.extend(lists());
    every.extend(cases());
    every
}

/// One node of every variant without subexpressions.
fn leaves() -> Vec<(Expression, Vec<&'static str>)> {
    [
        leaf("x"),
        Expression::Reference(reference()),
        Expression::MetricAggregate(reference()),
        Expression::UserAttribute("region".to_owned()),
        Expression::CurrentDate,
        Expression::CurrentTime,
        Expression::CurrentTimestamp,
    ]
    .into_iter()
    .map(|expression| (expression, vec![]))
    .collect()
}

/// One node of every variant with one subexpression, `a`.
fn one_operand() -> Vec<(Expression, Vec<&'static str>)> {
    [
        Expression::Unary {
            operator: UnaryOperator::Minus,
            operand: boxed("a"),
        },
        Expression::IsNull {
            operand: boxed("a"),
            negated: false,
        },
        Expression::Cast {
            operand: boxed("a"),
            target: CastTarget::Text,
        },
        Expression::Extract {
            part: ExtractPart::Year,
            operand: boxed("a"),
        },
        Expression::DateTrunc {
            unit: DateUnit::Month,
            operand: boxed("a"),
        },
    ]
    .into_iter()
    .map(|expression| (expression, vec!["a"]))
    .collect()
}

/// One node of every variant with two subexpressions, written `a` then `b`.
fn two_operands() -> Vec<(Expression, Vec<&'static str>)> {
    [
        Expression::Binary {
            operator: BinaryOperator::Add,
            left: boxed("a"),
            right: boxed("b"),
        },
        Expression::IsDistinctFrom {
            left: boxed("a"),
            right: boxed("b"),
            negated: true,
        },
        Expression::Like {
            operand: boxed("a"),
            pattern: boxed("b"),
            case: LikeCase::Insensitive,
            negated: false,
        },
        Expression::DateAdd {
            unit: DateUnit::Day,
            amount: boxed("a"),
            operand: boxed("b"),
        },
        Expression::DateDiff {
            unit: DateUnit::Year,
            start: boxed("a"),
            end: boxed("b"),
        },
    ]
    .into_iter()
    .map(|expression| (expression, vec!["a", "b"]))
    .collect()
}

/// One node of every variant with three subexpressions or a list, written `a`, `b`, `c`.
fn lists() -> Vec<(Expression, Vec<&'static str>)> {
    [
        Expression::InList {
            operand: boxed("a"),
            list: vec![leaf("b"), leaf("c")],
            negated: false,
        },
        Expression::Between {
            operand: boxed("a"),
            low: boxed("b"),
            high: boxed("c"),
            negated: false,
        },
        Expression::Function {
            function: ScalarFunction::Year,
            arguments: vec![leaf("a"), leaf("b"), leaf("c")],
        },
    ]
    .into_iter()
    .map(|expression| (expression, vec!["a", "b", "c"]))
    .collect()
}

/// A simple `CASE` with an `ELSE` and a searched `CASE` without one.
fn cases() -> Vec<(Expression, Vec<&'static str>)> {
    let branch = |condition: &str, result: &str| CaseBranch {
        condition: leaf(condition),
        result: leaf(result),
    };
    vec![
        (
            Expression::Case {
                operand: Some(boxed("a")),
                branches: vec![branch("b", "c"), branch("d", "e")],
                otherwise: Some(boxed("f")),
            },
            vec!["a", "b", "c", "d", "e", "f"],
        ),
        (
            Expression::Case {
                operand: None,
                branches: vec![branch("a", "b")],
                otherwise: None,
            },
            vec!["a", "b"],
        ),
    ]
}

/// One aggregate of every call, with and without a filter: the node, its arguments, and its
/// filter.
fn aggregates() -> Vec<(Expression, Vec<&'static str>, Vec<&'static str>)> {
    let calls = [
        (AggregateCall::CountRows, vec![]),
        (
            AggregateCall::Simple {
                function: SimpleAggregate::Sum,
                argument: boxed("a"),
            },
            vec!["a"],
        ),
        (
            AggregateCall::Distinct {
                function: DistinctAggregate::Count,
                argument: boxed("a"),
            },
            vec!["a"],
        ),
        (
            AggregateCall::Percentile {
                function: PercentileFunction::Continuous,
                fraction: boxed("a"),
                ordering: boxed("b"),
                direction: SortDirection::Descending,
            },
            vec!["a", "b"],
        ),
    ];
    calls
        .into_iter()
        .flat_map(|(call, arguments)| {
            [
                (
                    Expression::Aggregate {
                        call: call.clone(),
                        filter: None,
                    },
                    arguments.clone(),
                    vec![],
                ),
                (
                    Expression::Aggregate {
                        call,
                        filter: Some(boxed("z")),
                    },
                    arguments,
                    vec!["z"],
                ),
            ]
        })
        .collect()
}

#[test]
fn children_of_every_non_aggregate_variant_are_in_written_order() {
    for (expression, expected) in non_aggregates() {
        assert_eq!(texts(&expression.children()), expected, "{expression:?}");
    }
}

#[test]
fn children_outside_aggregates_equal_children_for_every_non_aggregate_variant() {
    for (expression, expected) in non_aggregates() {
        assert_eq!(
            texts(&expression.children_outside_aggregates()),
            expected,
            "{expression:?}"
        );
    }
}

#[test]
fn children_of_an_aggregate_are_its_arguments_then_its_filter() {
    for (expression, arguments, filter) in aggregates() {
        let expected: Vec<&str> = arguments.iter().chain(&filter).copied().collect();
        assert_eq!(texts(&expression.children()), expected, "{expression:?}");
        if let Expression::Aggregate { call, .. } = &expression {
            assert_eq!(texts(&call.arguments()), arguments, "{expression:?}");
        }
    }
}

#[test]
fn children_outside_aggregates_of_an_aggregate_are_only_its_filter() {
    for (expression, _, filter) in aggregates() {
        assert_eq!(
            texts(&expression.children_outside_aggregates()),
            filter,
            "{expression:?}"
        );
    }
}

#[test]
fn children_mut_of_every_variant_are_the_children_in_the_same_order() {
    let every = non_aggregates()
        .into_iter()
        .map(|(expression, _)| expression)
        .chain(
            aggregates()
                .into_iter()
                .map(|(expression, _, _)| expression),
        );
    for mut expression in every {
        let expected: Vec<Expression> = expression.children().into_iter().cloned().collect();
        let found: Vec<Expression> = expression
            .children_mut()
            .into_iter()
            .map(|child| child.clone())
            .collect();
        assert_eq!(found, expected, "{expression:?}");
    }
}

#[test]
fn arguments_mut_of_every_call_are_the_arguments_in_the_same_order() {
    for (expression, _, _) in aggregates() {
        if let Expression::Aggregate { mut call, .. } = expression {
            let expected: Vec<Expression> = call.arguments().into_iter().cloned().collect();
            let found: Vec<Expression> = call
                .arguments_mut()
                .into_iter()
                .map(|argument| argument.clone())
                .collect();
            assert_eq!(found, expected);
        }
    }
}

#[test]
fn a_child_changed_through_children_mut_changes_the_node() {
    let mut expression = Expression::Binary {
        operator: BinaryOperator::Add,
        left: boxed("a"),
        right: boxed("b"),
    };
    for child in expression.children_mut() {
        *child = leaf("c");
    }
    assert_eq!(texts(&expression.children()), ["c", "c"]);
}
