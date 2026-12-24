//! Join trees of the SQL form from 1.8.0 (SQJ-2.9 to SQJ-2.15), named after their rule IDs.

use menura_representations::query_tree::{JoinSides, RelationJoinKind, join_order};

use super::{assert_eqry_05, error, tree};
use crate::error::ParseErrorCode;

fn sides(sql: &str) -> Vec<(usize, usize, usize, usize, bool)> {
    tree(sql)
        .joins()
        .iter()
        .map(|join| {
            let JoinSides { left, right, comma } = &join.sides;
            (left.start, left.end, right.start, right.end, *comma)
        })
        .collect()
}

fn eqry_05_message(sql: &str) -> String {
    let error = error(sql);
    assert_eq!(error.code, ParseErrorCode::Eqry05, "`{sql}`: {error}");
    error.message
}

#[test]
fn sqj_2_9_using_reads_its_names_in_written_order() {
    let tree =
        tree("SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.bonus AS b USING (ename, \"job\")");
    let using = tree
        .joins()
        .first()
        .and_then(|join| join.using.as_ref())
        .map(|using| {
            using
                .names
                .iter()
                .map(|name| name.name.text().to_owned())
                .collect::<Vec<_>>()
        });
    assert_eq!(using, Some(vec!["ename".to_owned(), "job".to_owned()]));
    assert!(tree.joins().iter().all(|join| join.condition.is_none()));
}

#[test]
fn sqj_2_9_a_name_written_twice_in_using_is_outside_the_subset() {
    let message = eqry_05_message(
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d USING (deptno, \"DEPTNO\")",
    );
    assert!(message.contains("written twice in USING"), "{message}");
}

#[test]
fn sqj_2_9_a_using_list_that_does_not_parse_is_eqry_05() {
    for sql in [
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d USING deptno",
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d USING ()",
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d USING (e.deptno)",
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d USING (deptno",
    ] {
        assert_eqry_05(sql);
    }
}

#[test]
fn sqj_2_10_a_comma_is_a_cross_join_of_the_items() {
    assert_eq!(
        sides("SELECT AGG(e.m) AS m FROM s.emp AS e, s.dept AS d"),
        vec![(0, 1, 1, 2, true)]
    );
    assert_eq!(
        tree("SELECT AGG(e.m) AS m FROM s.emp AS e, s.dept AS d")
            .joins()
            .first()
            .map(|join| join.kind),
        Some(RelationJoinKind::Cross)
    );
}

#[test]
fn sqj_2_10_a_comma_binds_more_loosely_than_every_join() {
    let sql = "SELECT AGG(e.m) AS m FROM s.dept AS d, s.emp AS e JOIN s.pet AS p ON p.x = e.x";
    assert_eq!(sides(sql), vec![(0, 1, 1, 3, true), (1, 2, 2, 3, false)]);
}

#[test]
fn sqj_2_11_a_parenthesized_join_is_one_right_input() {
    let sql = "SELECT AGG(d.m) AS m FROM s.dept AS d LEFT JOIN (s.emp AS e JOIN s.pet AS p \
               ON p.x = e.x) ON e.y = d.y";
    assert_eq!(sides(sql), vec![(0, 1, 1, 3, false), (1, 2, 2, 3, false)]);
    let tree = tree(sql);
    let kinds: Vec<RelationJoinKind> = tree.joins().iter().map(|join| join.kind).collect();
    assert_eq!(kinds, vec![RelationJoinKind::Left, RelationJoinKind::Inner]);
}

#[test]
fn sqj_2_11_parentheses_around_one_relation_change_nothing() {
    let plain = sides("SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x");
    let parenthesized =
        sides("SELECT AGG(e.m) AS m FROM s.emp AS e JOIN ((s.dept AS d)) ON e.x = d.x");
    assert_eq!(plain, parenthesized);
    assert_eq!(
        sides("SELECT AGG(e.m) AS m FROM (s.emp AS e) JOIN s.dept AS d ON e.x = d.x"),
        plain
    );
}

#[test]
fn sqj_2_11_an_alias_after_a_parenthesized_join_is_outside_the_subset() {
    for sql in [
        "SELECT AGG(e.m) AS m FROM s.dept AS d JOIN (s.emp AS e JOIN s.pet AS p ON TRUE) AS x \
         ON TRUE",
        "SELECT AGG(e.m) AS m FROM s.dept AS d JOIN (s.emp AS e JOIN s.pet AS p ON TRUE) x \
         ON TRUE",
    ] {
        let message = eqry_05_message(sql);
        assert!(
            message.contains("an alias after a parenthesized join"),
            "{message}"
        );
    }
}

#[test]
fn sqj_2_11_a_parenthesized_relation_without_a_join_stays_outside_the_subset() {
    let message = eqry_05_message("SELECT AGG(e.m) AS m FROM (s.emp AS e)");
    assert!(
        message.contains("a parenthesized relation in FROM"),
        "{message}"
    );
}

#[test]
fn sqj_2_11_nesting_deeper_than_the_expression_bound_does_not_parse() {
    let depth = 300;
    let sql = format!(
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN {}s.dept AS d{} ON TRUE",
        "(".repeat(depth),
        ")".repeat(depth)
    );
    let message = eqry_05_message(&sql);
    assert!(message.contains("does not parse"), "{message}");
}

#[test]
fn sqj_2_12_natural_stays_outside_the_subset() {
    let message = eqry_05_message(
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN (s.dept AS d NATURAL JOIN s.pet AS p) ON TRUE",
    );
    assert!(message.contains("NATURAL"), "{message}");
}

#[test]
fn sqj_2_13_lateral_stays_outside_the_subset() {
    let message = eqry_05_message("SELECT AGG(e.m) AS m FROM s.emp AS e, LATERAL s.dept AS d");
    assert!(message.contains("LATERAL"), "{message}");
}

#[test]
fn sqj_2_14_join_order_takes_the_joins_inside_parentheses_first_and_commas_last() {
    let sql = "SELECT AGG(a.m) AS m FROM s.a AS a, s.b AS b, s.c AS c LEFT JOIN (s.d AS d JOIN \
               s.e AS x ON TRUE) ON TRUE";
    let tree = tree(sql);
    let sides: Vec<JoinSides> = tree.joins().iter().map(|join| join.sides.clone()).collect();
    // Joins by the relation they name: b (comma), c (comma), d (left join), x (inner join).
    assert_eq!(join_order(&sides), vec![3, 2, 0, 1]);
}

#[test]
fn sqj_2_15_on_conditions_are_checked_in_text_order() {
    let message = eqry_05_message(
        "SELECT AGG(d.m) AS m FROM s.dept AS d LEFT JOIN (s.emp AS e JOIN s.pet AS p \
         ON AGG(p.x) = 1) ON USER_ATTRIBUTE('a') = d.y",
    );
    assert!(message.contains("AGG(…) in ON"), "{message}");
}

#[test]
fn sqj_2_15_statement_level_constructs_come_before_the_select_items() {
    let message = eqry_05_message(
        "SELECT x, AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d USING (y, Y) GROUP BY x",
    );
    assert!(message.contains("written twice in USING"), "{message}");
}

#[test]
fn sqj_2_11_a_from_clause_that_does_not_parse_names_what_it_expected() {
    for (sql, expected) in [
        (
            "SELECT AGG(e.m) AS m FROM s.bonus AS b CROSS JOIN (s.emp AS e, s.dept AS d)",
            "expected `)`",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e LEFT s.dept AS d ON e.deptno = d.deptno",
            "expected JOIN",
        ),
    ] {
        let message = eqry_05_message(sql);
        assert!(message.contains(expected), "`{sql}`: {message}");
    }
}

#[test]
fn sqj_2_11_an_on_condition_that_does_not_parse_inside_parentheses_is_eqry_05() {
    assert_eqry_05(
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN (s.dept AS d JOIN s.loc AS l ON d.loc =) \
         ON e.deptno = d.deptno",
    );
}
