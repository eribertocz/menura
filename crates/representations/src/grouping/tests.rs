//! Unit tests of grouping sets and grouping items, named after their rule IDs.

use menura_model::expression::{
    BinaryOperator, CaseBranch, CastTarget, DateUnit, ExtractPart, LikeCase, ScalarFunction,
    UnaryOperator,
};

use super::*;

fn set(keys: &[usize]) -> GroupingSet {
    GroupingSet::new(keys.to_vec(), String::new())
}

#[test]
fn sqg_3_1_grouping_bits_follow_argument_order() {
    let finest = set(&[0, 1]);
    let coarser = set(&[0]);
    let total = set(&[]);
    assert_eq!(GroupingItem::term_value(&[0, 1], &finest), 0);
    assert_eq!(GroupingItem::term_value(&[0, 1], &coarser), 1);
    assert_eq!(GroupingItem::term_value(&[0, 1], &total), 3);
    assert_eq!(GroupingItem::term_value(&[1, 0], &coarser), 2);
}

#[test]
fn sqg_3_3_grouping_is_zero_when_every_key_is_present() {
    let Some(placeholder) = GroupingItem::placeholder(0) else {
        panic!("a placeholder");
    };
    let item = GroupingItem::new(placeholder, vec![vec![0]]);
    assert!(item.is_lone_term());
    assert_eq!(item.value(&set(&[0])), integer(0).unwrap());
    assert_eq!(item.value(&set(&[])), integer(1).unwrap());
}

/// An expression with a leaf of `leaf` at every child position a grouping item may hold:
/// each leaf is `leaf(0)` or `leaf(1)`.
fn every_node(leaf: &dyn Fn(usize) -> Expression) -> Expression {
    let mut arguments = predicate_nodes(leaf);
    arguments.extend(other_nodes(leaf));
    Expression::Function {
        function: ScalarFunction::Year,
        arguments,
    }
}

/// The operator and predicate nodes of [`every_node`].
fn predicate_nodes(leaf: &dyn Fn(usize) -> Expression) -> Vec<Expression> {
    let boxed = |index| Box::new(leaf(index));
    vec![
        Expression::Unary {
            operator: UnaryOperator::Minus,
            operand: boxed(0),
        },
        Expression::Binary {
            operator: BinaryOperator::Add,
            left: boxed(0),
            right: boxed(1),
        },
        Expression::IsNull {
            operand: boxed(1),
            negated: false,
        },
        Expression::IsDistinctFrom {
            left: boxed(0),
            right: boxed(1),
            negated: true,
        },
        Expression::InList {
            operand: boxed(0),
            list: vec![leaf(1), leaf(0)],
            negated: false,
        },
        Expression::Between {
            operand: boxed(1),
            low: boxed(0),
            high: boxed(1),
            negated: false,
        },
        Expression::Like {
            operand: boxed(0),
            pattern: boxed(1),
            case: LikeCase::Sensitive,
            negated: false,
        },
    ]
}

/// The `CASE`, `CAST`, date and leaf nodes of [`every_node`].
fn other_nodes(leaf: &dyn Fn(usize) -> Expression) -> Vec<Expression> {
    let boxed = |index| Box::new(leaf(index));
    vec![
        Expression::Case {
            operand: Some(boxed(0)),
            branches: vec![CaseBranch {
                condition: leaf(1),
                result: leaf(0),
            }],
            otherwise: Some(boxed(1)),
        },
        Expression::Cast {
            operand: boxed(0),
            target: CastTarget::Text,
        },
        Expression::Extract {
            part: ExtractPart::Year,
            operand: boxed(1),
        },
        Expression::DateTrunc {
            unit: DateUnit::Year,
            operand: boxed(0),
        },
        Expression::DateAdd {
            unit: DateUnit::Year,
            amount: boxed(1),
            operand: boxed(0),
        },
        Expression::DateDiff {
            unit: DateUnit::Year,
            start: boxed(0),
            end: boxed(1),
        },
        Expression::CurrentDate,
    ]
}

#[test]
fn sqg_1_2_every_grouping_term_is_replaced_by_its_value() {
    let item = GroupingItem::new(
        every_node(&|index| GroupingItem::placeholder(index).unwrap()),
        vec![vec![0, 1], vec![1]],
    );
    assert!(!item.is_lone_term());
    for (keys, first, second) in [(&[0, 1][..], 0, 0), (&[0][..], 1, 1), (&[][..], 3, 1)] {
        let values = [first, second];
        let expected = every_node(&|index| integer(values[index]).unwrap());
        assert_eq!(item.value(&set(keys)), expected, "{keys:?}");
    }
}

#[test]
fn sqg_3_1_placeholders_name_their_term() {
    let placeholder = GroupingItem::placeholder(7).unwrap();
    let Expression::Reference(reference) = &placeholder else {
        panic!("a reference");
    };
    assert_eq!(GroupingItem::placeholder_index(reference), Some(7));
    assert_eq!(GroupingItem::placeholder_name(7), "#7");
    let item = GroupingItem::new(placeholder.clone(), vec![vec![2]]);
    assert_eq!(item.expression(), &placeholder);
    assert_eq!(item.calls(), &[vec![2]]);
    let references = [
        (None, Identifier::regular("region")),
        (Identifier::regular("s"), Identifier::delimited("#1")),
        (None, Identifier::delimited("#x")),
        (None, Identifier::delimited("y")),
    ];
    for (qualifier, name) in references {
        let other = Reference {
            qualifier,
            name: name.unwrap(),
        };
        assert_eq!(GroupingItem::placeholder_index(&other), None, "{other:?}");
    }
}

#[test]
fn sqg_2_2_a_set_keeps_each_key_once_and_its_written_form() {
    let set = GroupingSet::new(vec![2, 0, 2], "(c, a)".to_owned());
    assert_eq!(set.keys(), &[0, 2]);
    assert!(set.has_key(2) && !set.has_key(1));
    assert_eq!(set.written(), "(c, a)");
    let sets = GroupingSets::new(vec![set.clone()]).unwrap();
    assert_eq!(sets.sets(), &[set]);
}

#[test]
fn sqg_6_1_absent_keys_are_known() {
    let sets = GroupingSets::new(vec![set(&[0, 1]), set(&[0])]).unwrap();
    assert!(!sets.is_sometimes_absent(0));
    assert!(sets.is_sometimes_absent(1));
    assert!(GroupingSets::new(Vec::new()).is_none());
}
