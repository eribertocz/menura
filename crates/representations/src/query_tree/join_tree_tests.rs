//! Unit tests of the join tree of `FROM` (SQJ-2.10, SQJ-2.11, SQJ-2.14, SQJ-4.6, SQJ-4.9).

use super::{JoinSides, RelationJoinKind, join_order, paddable, paddable_relations};

fn sides(left: std::ops::Range<usize>, right: std::ops::Range<usize>, comma: bool) -> JoinSides {
    JoinSides { left, right, comma }
}

#[test]
fn sqj_2_14_a_chain_join_has_every_earlier_relation_on_its_left() {
    let chain = JoinSides::chain(2);
    assert_eq!(chain, sides(0..3, 3..4, false));
    assert!(chain.has_one_right_relation());
    assert_eq!(chain.scope(), 0..4);
}

#[test]
fn sqj_2_11_a_parenthesized_right_input_has_more_than_one_relation() {
    let outer = sides(0..1, 1..3, false);
    assert!(!outer.has_one_right_relation());
    assert_eq!(outer.scope(), 0..3);
}

#[test]
fn sqj_2_14_join_order_without_commas_or_parentheses_is_text_order() {
    let chain: Vec<JoinSides> = (0..3).map(JoinSides::chain).collect();
    assert_eq!(join_order(&chain), vec![0, 1, 2]);
}

#[test]
fn sqj_2_14_join_order_takes_parenthesized_joins_first_and_commas_last() {
    // `a, b JOIN (c JOIN d ON …) ON …`
    let joins = [
        sides(0..1, 1..4, true),
        sides(1..2, 2..4, false),
        sides(2..3, 3..4, false),
    ];
    assert_eq!(join_order(&joins), vec![2, 1, 0]);
}

#[test]
fn sqj_2_10_commas_are_taken_left_to_right() {
    // `a, b, c`
    let joins = [sides(0..1, 1..2, true), sides(0..2, 2..3, true)];
    assert_eq!(join_order(&joins), vec![0, 1]);
}

#[test]
fn sqj_4_9_a_left_join_pads_every_relation_of_its_right_input() {
    let left = sides(0..1, 1..3, false);
    let inner = sides(1..2, 2..3, false);
    let joins = [
        (RelationJoinKind::Left, &left),
        (RelationJoinKind::Inner, &inner),
    ];
    assert_eq!(paddable_relations(3, &joins), vec![false, true, true]);
}

#[test]
fn sqj_4_9_a_right_join_pads_its_left_input_and_a_full_join_both() {
    let right = sides(0..2, 2..3, false);
    assert_eq!(
        paddable_relations(4, &[(RelationJoinKind::Right, &right)]),
        vec![true, true, false, false]
    );
    let full = sides(1..2, 2..4, false);
    assert_eq!(
        paddable_relations(4, &[(RelationJoinKind::Full, &full)]),
        vec![false, true, true, true]
    );
}

#[test]
fn sqj_4_6_cross_and_inner_joins_pad_nothing() {
    let comma = sides(0..1, 1..2, true);
    let inner = sides(0..2, 2..3, false);
    let joins = [
        (RelationJoinKind::Cross, &comma),
        (RelationJoinKind::Inner, &inner),
    ];
    assert_eq!(paddable_relations(3, &joins), vec![false; 3]);
}

#[test]
fn sqj_4_6_a_side_beyond_the_relations_is_ignored() {
    let beyond = sides(0..1, 1..5, false);
    assert_eq!(
        paddable_relations(2, &[(RelationJoinKind::Left, &beyond)]),
        vec![false, true]
    );
}

#[test]
fn sqj_4_6_paddable_by_kinds_matches_the_chain_sides() {
    let kinds = [
        RelationJoinKind::Inner,
        RelationJoinKind::Right,
        RelationJoinKind::Left,
        RelationJoinKind::Full,
    ];
    let chain: Vec<JoinSides> = (0..kinds.len()).map(JoinSides::chain).collect();
    let joins: Vec<(RelationJoinKind, &JoinSides)> = kinds.iter().copied().zip(&chain).collect();
    assert_eq!(
        paddable(&kinds),
        paddable_relations(kinds.len() + 1, &joins)
    );
    assert_eq!(paddable(&kinds), vec![true; 5]);
}
