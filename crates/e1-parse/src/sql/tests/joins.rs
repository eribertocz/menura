//! Joins of the SQL form (SQJ-2), named after their rule IDs.

use menura_representations::query_tree::RelationJoinKind;

use super::{assert_eqry_05, error, tree};
use crate::error::ParseErrorCode;

const DEPARTMENTS: &str = "SELECT d.dname, AGG(e.sum_sal) AS sal FROM m.emp AS e";

fn kinds(sql: &str) -> Vec<RelationJoinKind> {
    tree(sql).joins().iter().map(|join| join.kind).collect()
}

fn eqry_05_message(sql: &str) -> String {
    let error = error(sql);
    assert_eq!(error.code, ParseErrorCode::Eqry05, "`{sql}`: {error}");
    error.message
}

#[test]
fn sqj_2_1_reads_every_join_kind_left_to_right() {
    use RelationJoinKind::{Cross, Full, Inner, Left, Right};
    let sql = "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS a ON e.x = a.x \
               INNER JOIN s.dept AS b ON e.x = b.x LEFT JOIN s.dept AS c ON e.x = c.x \
               LEFT OUTER JOIN s.dept d ON e.x = d.x RIGHT JOIN s.dept AS f ON e.x = f.x \
               RIGHT OUTER JOIN s.dept AS g ON e.x = g.x FULL JOIN s.dept AS h ON TRUE \
               FULL OUTER JOIN s.dept AS i ON e.x = i.x CROSS JOIN s.dept AS j";
    assert_eq!(
        kinds(sql),
        vec![Inner, Inner, Left, Left, Right, Right, Full, Full, Cross]
    );
    let tree = tree(sql);
    let joins = tree.joins();
    assert_eq!(
        joins.first().map(|join| join.relation.dataset.text()),
        Some("dept")
    );
    assert_eq!(
        joins
            .get(3)
            .and_then(|join| join.relation.alias.as_ref())
            .map(menura_model::expression::Identifier::text),
        Some("d")
    );
    assert!(joins.last().is_some_and(|join| join.condition.is_none()));
    assert!(joins.first().is_some_and(|join| join.condition.is_some()));
}

#[test]
fn sqj_2_1_a_join_in_from_is_no_longer_outside_the_subset() {
    let tree = tree(&format!(
        "{DEPARTMENTS} JOIN m.dept AS d ON e.deptno = d.deptno GROUP BY 1"
    ));
    assert_eq!(tree.joins().len(), 1);
    assert_eq!(
        tree.relation().map(|relation| relation.dataset.text()),
        Some("emp")
    );
}

#[test]
fn sqj_2_1_left_and_right_stay_functions_before_a_parenthesis() {
    let sql = "SELECT LEFT(d.dname, 1) AS l, AGG(e.m) AS m FROM s.emp AS e \
               JOIN s.dept AS d ON RIGHT(e.x, 1) = d.x GROUP BY 1";
    assert_eq!(kinds(sql), vec![RelationJoinKind::Inner]);
}

#[test]
fn sqj_2_2_constructs_outside_the_subset_are_named() {
    for (sql, construct) in [
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d USING (x)",
            "USING",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e NATURAL JOIN s.dept AS d",
            "NATURAL",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e, s.dept AS d",
            "relations separated by commas",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN (s.dept AS d) ON TRUE",
            "a parenthesized join",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN LATERAL s.dept AS d ON TRUE",
            "LATERAL",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e SEMI JOIN s.dept AS d ON TRUE",
            "SEMI JOIN",
        ),
    ] {
        let message = eqry_05_message(sql);
        assert!(message.contains(construct), "`{sql}`: {message}");
    }
}

#[test]
fn sqj_2_2_other_joins_and_targets_are_named() {
    for (sql, construct) in [
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e LEFT ANTI JOIN s.dept AS d ON TRUE",
            "ANTI JOIN",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e ASOF JOIN s.dept AS d ON TRUE",
            "ASOF JOIN",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e POSITIONAL JOIN s.dept AS d",
            "POSITIONAL JOIN",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN range(3) AS d ON TRUE",
            "a join to something other than a relation",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d",
            "a JOIN without ON",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e CROSS JOIN s.dept AS d ON TRUE",
            "CROSS JOIN with ON",
        ),
    ] {
        let message = eqry_05_message(sql);
        assert!(message.contains(construct), "`{sql}`: {message}");
    }
}

#[test]
fn sqj_2_2_the_first_construct_in_text_order_is_reported() {
    let message = eqry_05_message(
        "SELECT AGG(e.m) AS m FROM s.emp AS e CROSS JOIN s.dept AS d ON TRUE NATURAL JOIN s.x",
    );
    assert!(message.contains("CROSS JOIN with ON"), "{message}");
}

#[test]
fn sqj_2_3_two_equal_exposed_names_are_outside_the_subset() {
    for sql in [
        "SELECT AGG(e.m) AS m FROM s.emp JOIN s.emp ON TRUE",
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS \"E\" ON TRUE",
        "SELECT AGG(e.m) AS m FROM s.emp AS dept JOIN s.dept ON TRUE",
    ] {
        let message = eqry_05_message(sql);
        assert!(message.contains("exposed name"), "`{sql}`: {message}");
    }
    let tree = tree("SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.emp AS c ON e.x = c.x");
    assert_eq!(tree.joins().len(), 1);
}

#[test]
fn sqj_2_4_every_reference_is_qualified() {
    for sql in [
        "SELECT dname, AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x GROUP BY 1",
        "SELECT AGG(m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x",
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON x = d.x",
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x WHERE dname = 'A'",
        "SELECT AGG(e.m) + AGG(n) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x",
    ] {
        let message = eqry_05_message(sql);
        assert!(message.contains("unqualified"), "`{sql}`: {message}");
    }
    assert_eqry_05("SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON s.emp.x = d.x");
}

#[test]
fn sqj_2_4_output_names_and_positions_are_not_references() {
    let tree = tree(
        "SELECT d.dname, AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x \
         GROUP BY 1 ORDER BY dname, m DESC",
    );
    assert_eq!(tree.order().len(), 2);
}

#[test]
fn sqj_2_5_on_admits_no_aggregate_and_no_user_attribute() {
    for (sql, construct) in [
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON AGG(e.m) > 1",
            "AGG(…) in ON",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON SUM(e.x) > 1",
            "aggregate function",
        ),
        (
            "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d \
             ON USER_ATTRIBUTE('x') = d.x",
            "USER_ATTRIBUTE",
        ),
    ] {
        let message = eqry_05_message(sql);
        assert!(message.contains(construct), "`{sql}`: {message}");
    }
}

#[test]
fn sqj_2_5_on_may_read_no_field() {
    let tree = tree("SELECT AGG(e.m) AS m FROM s.emp AS e FULL JOIN s.dept AS d ON TRUE");
    assert_eq!(tree.joins().len(), 1);
}

#[test]
fn sqj_2_6_a_dimension_item_reads_one_relation() {
    let message = eqry_05_message(
        "SELECT e.ename || d.dname AS n, AGG(e.m) AS m FROM s.emp AS e \
         JOIN s.dept AS d ON e.x = d.x GROUP BY 1",
    );
    assert!(message.contains("two relations"), "{message}");
    let ratio =
        tree("SELECT AGG(e.m) / AGG(d.n) AS r FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x");
    assert_eq!(ratio.columns().iter().count(), 1);
    let unknown = tree(
        "SELECT x.a || x.b AS n, AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x \
         GROUP BY 1",
    );
    assert_eq!(unknown.columns().iter().count(), 2);
}

#[test]
fn sqj_2_7_where_may_read_several_relations() {
    let tree = tree(
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x \
         WHERE e.a = d.b",
    );
    assert_eq!(tree.filters().len(), 1);
}

#[test]
fn sqj_2_8_select_items_come_before_on_conditions() {
    let message = eqry_05_message(
        "SELECT dname, AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON AGG(e.m) > 1 \
         GROUP BY 1",
    );
    assert!(message.contains("unqualified"), "{message}");
}

#[test]
fn sqj_2_8_on_conditions_come_after_the_agg_check_and_before_where() {
    let message = eqry_05_message(
        "SELECT d.dname FROM s.emp AS e JOIN s.dept AS d ON AGG(e.m) > 1 GROUP BY 1",
    );
    assert!(message.contains("no AGG"), "{message}");
    let message = eqry_05_message(
        "SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON AGG(e.m) > 1 \
         JOIN s.x AS x ON SUM(x.a) > 1 WHERE dname = 'A'",
    );
    assert!(message.contains("AGG(…) in ON"), "{message}");
}

#[test]
fn sqj_2_8_an_unqualified_item_comes_before_its_missing_alias() {
    let message = eqry_05_message(
        "SELECT UPPER(dname), AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS d ON e.x = d.x \
         GROUP BY 1",
    );
    assert!(message.contains("unqualified"), "{message}");
}

#[test]
fn sqj_2_8_statement_constructs_come_before_the_items() {
    let message = eqry_05_message(
        "SELECT dname, AGG(e.m) AS m FROM s.emp AS e JOIN s.dept AS e ON e.x = e.x GROUP BY 1",
    );
    assert!(message.contains("exposed name"), "{message}");
    let message =
        eqry_05_message("SELECT AGG(e.m) AS m FROM s.emp AS e JOIN s.x.dept AS d ON TRUE");
    assert!(message.contains("<model>.<dataset>"), "{message}");
}

#[test]
fn sqj_2_8_a_query_without_a_join_is_unchanged() {
    let tree = tree("SELECT region, AGG(m) AS m FROM slice.sales AS s GROUP BY 1");
    assert!(tree.joins().is_empty());
}
