//! Grouping elements and grouping items (SQG-2, SQG-3) and the order of their checks
//! (SQG-4.1).

use menura_representations::query_tree::{QueryMetricKind, QueryTree};

use super::{assert_eqry_05, error, tree};
use crate::error::ParseErrorCode;

/// The keys of each grouping set of `tree`, by item position, in the order of the sets.
fn sets(tree: &QueryTree) -> Vec<Vec<usize>> {
    tree.grouping()
        .map(|grouping| {
            grouping
                .sets()
                .iter()
                .map(|set| set.keys().to_vec())
                .collect()
        })
        .unwrap_or_default()
}

fn message_of(sql: &str) -> String {
    error(sql).message
}

#[test]
fn sqg_1_1_a_group_by_without_grouping_elements_has_no_grouping_sets() {
    let tree = tree("SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region");
    assert!(tree.grouping().is_none());
}

#[test]
fn sqg_2_1_keys_name_items_by_expression_or_position() {
    let tree = tree(
        "SELECT region, channel, AGG(m) AS m FROM slice.sales \
         GROUP BY GROUPING SETS ((region, 2), (2), ())",
    );
    assert_eq!(sets(&tree), vec![vec![0, 1], vec![1], vec![]]);
}

#[test]
fn sqg_2_1_a_key_that_names_no_item_is_eqry_05() {
    assert_eqry_05("SELECT region, AGG(m) AS m FROM slice.sales GROUP BY ROLLUP (region, channel)");
    assert_eqry_05("SELECT region, AGG(m) AS m FROM slice.sales GROUP BY CUBE (2)");
}

#[test]
fn sqg_2_1_an_item_listed_by_no_element_is_e1_4_7() {
    let message =
        message_of("SELECT region, channel, AGG(m) AS m FROM slice.sales GROUP BY ROLLUP (region)");
    assert!(message.contains("channel"), "{message}");
}

#[test]
fn sqg_2_2_a_key_written_twice_in_a_set_counts_once() {
    let tree = tree(
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY GROUPING SETS ((region, region, 1))",
    );
    assert_eq!(sets(&tree), vec![vec![0]]);
}

#[test]
fn sqg_2_3_equal_sets_are_kept() {
    let tree = tree(
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY GROUPING SETS ((region), (region))",
    );
    assert_eq!(sets(&tree), vec![vec![0], vec![0]]);
}

#[test]
fn sqg_2_4_sixty_four_sets_are_allowed_and_sixty_five_are_not() {
    let items = "a, b, c, d, e, f";
    let tree = tree(&format!(
        "SELECT {items}, AGG(m) AS m FROM slice.sales GROUP BY CUBE ({items})"
    ));
    assert_eq!(sets(&tree).len(), 64);
    let message = message_of(&format!(
        "SELECT {items}, AGG(m) AS m FROM slice.sales GROUP BY CUBE ({items}), \
         GROUPING SETS ((a), ())"
    ));
    assert!(message.contains("128 grouping sets"), "{message}");
}

#[test]
fn sqg_2_5_constructs_outside_the_subset_are_eqry_05() {
    for group_by in [
        "ROLLUP (region, CUBE (channel))",
        "GROUPING SETS ((region), ROLLUP (channel))",
        "CUBE (GROUPING SETS ((region)))",
        "ROLLUP ()",
        "CUBE ()",
        "ALL, region",
        "region, ALL",
        "(region, channel)",
        "ROLLUP ((region, channel))",
    ] {
        assert_eqry_05(&format!(
            "SELECT region, channel, AGG(m) AS m FROM slice.sales GROUP BY {group_by}"
        ));
    }
}

#[test]
fn sqg_2_6_group_by_all_is_one_set_of_every_non_aggregated_item() {
    let tree = tree("SELECT region, channel, AGG(m) AS m FROM slice.sales GROUP BY ALL");
    assert!(tree.grouping().is_none());
}

#[test]
fn sqg_3_1_grouping_names_its_arguments_by_item_position() {
    let tree = tree(
        "SELECT region, channel, GROUPING (channel, region) AS g, AGG(m) AS m \
         FROM slice.sales GROUP BY CUBE (region, channel)",
    );
    let grouping = tree
        .columns()
        .metrics()
        .find_map(|metric| match &metric.kind {
            QueryMetricKind::Grouping(item) => Some(item.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(grouping.calls(), &[vec![1, 0]]);
}

#[test]
fn sqg_3_2_a_grouping_item_needs_an_alias() {
    let error = error(
        "SELECT region, GROUPING (region), AGG(m) AS m FROM slice.sales GROUP BY ROLLUP (region)",
    );
    assert_eq!(error.code, ParseErrorCode::Eqry13, "{}", error.message);
}

#[test]
fn sqg_3_3_a_grouping_item_is_allowed_with_one_set() {
    let tree =
        tree("SELECT region, GROUPING (region) AS g, AGG(m) AS m FROM slice.sales GROUP BY region");
    assert_eq!(sets(&tree), vec![vec![0]]);
}

#[test]
fn sqg_3_4_grouping_elsewhere_than_in_a_grouping_item_is_eqry_05() {
    for sql in [
        "SELECT region, AGG(m) AS m FROM slice.sales WHERE GROUPING (region) = 0 \
         GROUP BY ROLLUP (region)",
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY ROLLUP (region), GROUPING (region)",
        "SELECT region, GROUPING (region) + AGG(m) AS g FROM slice.sales GROUP BY ROLLUP (region)",
        "SELECT region, GROUPING (region) || region AS g, AGG(m) AS m FROM slice.sales \
         GROUP BY ROLLUP (region)",
        "SELECT region, GROUPING (channel) AS g, AGG(m) AS m FROM slice.sales \
         GROUP BY ROLLUP (region)",
        "SELECT region, GROUPING (1) AS g, AGG(m) AS m FROM slice.sales GROUP BY ROLLUP (region)",
        "SELECT region, GROUPING () AS g, AGG(m) AS m FROM slice.sales GROUP BY ROLLUP (region)",
    ] {
        assert_eqry_05(sql);
    }
}

#[test]
fn sqg_3_4_grouping_takes_at_most_31_arguments() {
    let arguments = vec!["region"; 32].join(", ");
    let message = message_of(&format!(
        "SELECT region, GROUPING ({arguments}) AS g, AGG(m) AS m FROM slice.sales \
         GROUP BY ROLLUP (region)"
    ));
    assert!(message.contains("32 arguments"), "{message}");
    let arguments = vec!["region"; 31].join(", ");
    tree(&format!(
        "SELECT region, GROUPING ({arguments}) AS g, AGG(m) AS m FROM slice.sales \
         GROUP BY ROLLUP (region)"
    ));
}

#[test]
fn sqg_4_1_a_construct_is_reported_before_a_key_that_names_no_item() {
    let message = message_of(
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY channel, ROLLUP (region, CUBE (x))",
    );
    assert!(message.contains("channel"), "{message}");
    let message = message_of(
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY ROLLUP (region, CUBE (x)), channel",
    );
    assert!(message.contains("inside ROLLUP"), "{message}");
}

#[test]
fn sqg_4_1_the_bound_comes_after_the_keys_and_before_e1_4_7() {
    let items = "a, b, c, d, e, f, g";
    let message = message_of(&format!(
        "SELECT {items}, h, AGG(m) AS m FROM slice.sales GROUP BY CUBE ({items}), z"
    ));
    assert!(message.contains('z'), "{message}");
    let message = message_of(&format!(
        "SELECT {items}, h, AGG(m) AS m FROM slice.sales GROUP BY CUBE ({items})"
    ));
    assert!(message.contains("128 grouping sets"), "{message}");
}

#[test]
fn sqg_4_1_a_mixed_item_is_reported_before_e1_4_8() {
    let message = message_of(
        "SELECT region, GROUPING (region) + AGG(m) AS g, AGG(m) + 1 AS h FROM slice.sales \
         GROUP BY ROLLUP (region)",
    );
    assert!(message.contains("calls GROUPING"), "{message}");
}

#[test]
fn sqg_4_1_grouping_items_are_checked_after_group_by() {
    let message = message_of(
        "SELECT region, GROUPING (channel) AS g, AGG(m) AS m FROM slice.sales \
         GROUP BY ROLLUP (region), other",
    );
    assert!(message.contains("other"), "{message}");
}

#[test]
fn sqg_2_2_a_parenthesized_key_is_the_set_of_that_key() {
    let tree = tree(
        "SELECT region, channel, AGG(m) AS m FROM slice.sales GROUP BY (region), ROLLUP (channel)",
    );
    assert_eq!(sets(&tree), vec![vec![0, 1], vec![0]]);
}

#[test]
fn sqg_2_5_malformed_and_nested_sets_are_eqry_05() {
    for group_by in [
        "GROUPING SETS ()",
        "GROUPING SETS ((region, ROLLUP (channel)))",
        "ROLLUP (region, (channel, region))",
        "ROLLUP (region, )",
    ] {
        assert_eqry_05(&format!(
            "SELECT region, channel, AGG(m) AS m FROM slice.sales GROUP BY {group_by}"
        ));
    }
}

#[test]
fn sqg_2_1_keys_of_every_element_are_read_in_a_query_with_a_join() {
    let tree = tree(
        "SELECT s.region, s.channel, AGG(s.m) AS m FROM slice.sales AS s \
         JOIN slice.stores AS t ON s.store = t.store \
         GROUP BY ROLLUP (s.region), CUBE (s.channel), GROUPING SETS ((s.region), ())",
    );
    assert_eq!(sets(&tree).len(), 8);
}

#[test]
fn sqg_3_1_grouping_is_a_call_only_before_an_opening_parenthesis() {
    let tree =
        tree("SELECT s.grouping, grouping, AGG(s.m) AS m FROM slice.sales AS s GROUP BY 1, 2");
    assert!(tree.grouping().is_none());
    assert_eqry_05(
        "SELECT region, GROUPING (region AS g, AGG(m) AS m FROM slice.sales GROUP BY region",
    );
}
