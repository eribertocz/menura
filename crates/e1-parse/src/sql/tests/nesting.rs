//! Unit tests of the nested queries of the SQL form (SQN-1, SQN-2, SQN-4.2, SQN-4.3), named after
//! their rule IDs.

use std::fmt::Write as _;

use menura_representations::query_tree::{NestedRelation, QueryTree, SubqueryClause};

use super::{assert_eqry_05, error, output_names, tree};
use crate::error::ParseErrorCode;

/// The scott-like queries of the Apache Ossie suite, in the slice model's names.
const A10: &str = "WITH staff AS (SELECT region, total_amount AS payroll FROM slice.sales \
                   WHERE channel IN ('web', 'shop')) \
                   SELECT region, AGG(payroll) AS payroll FROM staff GROUP BY region";

fn nesting(tree: &QueryTree) -> &menura_representations::query_tree::QueryNesting {
    tree.nesting().expect("the block has nested queries")
}

#[test]
fn sqn_1_1_constructs_outside_the_chapter_stay_eqry_05() {
    for sql in [
        "WITH RECURSIVE t AS (SELECT region FROM slice.sales) SELECT AGG(m) AS m FROM t",
        "WITH t (r) AS (SELECT region FROM slice.sales) SELECT AGG(m) AS m FROM t",
        "SELECT AGG(m) AS m FROM slice.sales WHERE region IN (SELECT region FROM slice.sales)",
        "SELECT AGG(m) AS m FROM slice.sales WHERE EXISTS (SELECT region FROM slice.sales)",
        "SELECT AGG(m) AS m FROM slice.sales WHERE NOT EXISTS (SELECT region FROM slice.sales)",
        "SELECT AGG(m) AS m FROM slice.sales WHERE amount > ALL (SELECT AGG(m) FROM slice.sales)",
        "SELECT AGG(m) AS m FROM (WITH t AS (SELECT 1) SELECT 1) AS x",
        "SELECT AGG(m) AS m FROM slice.sales OFFSET 2",
    ] {
        assert_eqry_05(sql);
    }
}

#[test]
fn sqn_1_2_a_cte_body_is_a_nested_query_of_the_top_level_block() {
    let tree = tree(A10);
    let nesting = nesting(&tree);
    assert_eq!(nesting.ctes.len(), 1);
    assert_eq!(nesting.ctes[0].name.text(), "staff");
    assert_eq!(output_names(&nesting.ctes[0].query), ["region", "payroll"]);
    assert_eq!(nesting.relations, vec![Some(NestedRelation::Cte(0))]);
}

#[test]
fn sqn_1_3_an_unaggregated_nested_block_parses() {
    let tree = tree(A10);
    let body = &nesting(&tree).ctes[0].query;
    assert_eq!(output_names(body), ["region", "payroll"]);
    assert!(body.nesting().is_some_and(|nesting| nesting.unaggregated));
}

#[test]
fn sqn_1_5_more_than_16_levels_of_nesting_are_rejected() {
    let mut sql = String::from("SELECT AGG(m) AS m FROM slice.sales");
    for _ in 0..17 {
        sql = format!("SELECT AGG(m) AS m FROM ({sql}) AS t");
    }
    let error = error(&sql);
    assert_eq!(error.code, ParseErrorCode::Eqry05);
    assert!(error.message.contains("16 levels"), "{}", error.message);
}

#[test]
fn sqn_1_5_more_than_256_cte_copies_are_rejected() {
    let mut sql = String::from("WITH c0 AS (SELECT region FROM slice.sales)");
    for index in 1..=8 {
        let before = index - 1;
        write!(
            sql,
            ", c{index} AS (SELECT a.region FROM c{before} AS a JOIN c{before} AS b ON TRUE)"
        )
        .expect("writing to a string does not fail");
    }
    sql.push_str(" SELECT AGG(m) AS m FROM c8 AS x JOIN c8 AS y ON TRUE");
    let error = error(&sql);
    assert_eq!(error.code, ParseErrorCode::Eqry05);
    assert!(
        error.message.contains("256 block instances"),
        "{}",
        error.message
    );
}

#[test]
fn sqn_2_1_two_ctes_with_equal_names_are_rejected() {
    assert_eqry_05(
        "WITH t AS (SELECT region FROM slice.sales), T AS (SELECT region FROM slice.sales) \
         SELECT AGG(m) AS m FROM t",
    );
}

#[test]
fn sqn_2_1_a_cte_that_names_itself_or_a_later_cte_is_rejected() {
    assert_eqry_05("WITH t AS (SELECT region FROM t) SELECT AGG(m) AS m FROM t");
    assert_eqry_05(
        "WITH a AS (SELECT region FROM b), b AS (SELECT region FROM slice.sales) \
         SELECT AGG(m) AS m FROM a",
    );
}

#[test]
fn sqn_2_2_a_relation_of_one_part_that_names_no_cte_is_left_to_e2() {
    let tree = tree("SELECT AGG(m) AS m FROM sales");
    assert!(matches!(
        nesting(&tree).relations.as_slice(),
        [Some(NestedRelation::Unknown(name))] if name.text() == "sales"
    ));
    assert_eqry_05("SELECT AGG(m) AS m FROM a.b.c");
}

#[test]
fn sqn_2_3_a_derived_table_needs_an_alias() {
    assert_eqry_05("SELECT AGG(m) AS m FROM (SELECT region FROM slice.sales)");
    let tree = tree(
        "SELECT t.region, AGG(s.m) AS m FROM slice.sales AS s \
         JOIN (SELECT region FROM slice.sales GROUP BY region ORDER BY AGG(m) DESC LIMIT 2) AS t \
         ON s.region = t.region GROUP BY t.region",
    );
    let Some(Some(NestedRelation::Derived(derived))) = nesting(&tree).relations.get(1) else {
        panic!("the joined relation is a derived table");
    };
    assert_eq!(output_names(derived), ["region"]);
    assert_eq!(nesting(derived).hidden_metrics.len(), 1);
}

#[test]
fn sqn_2_4_star_expands_over_nested_relations_only() {
    let tree = tree(
        "WITH a AS (SELECT region, total_amount AS payroll FROM slice.sales), \
         b AS (SELECT * FROM a) SELECT region, AGG(payroll) AS p FROM b GROUP BY region",
    );
    assert_eq!(
        output_names(&nesting(&tree).ctes[1].query),
        ["region", "payroll"]
    );
    assert_eqry_05("SELECT * FROM slice.sales");
}

#[test]
fn sqn_2_5_a_scalar_subquery_has_one_aggregated_block() {
    let tree = tree(
        "SELECT region, AGG(n) AS n FROM slice.sales \
         WHERE amount > (SELECT AGG(average) FROM slice.sales) GROUP BY region",
    );
    let nesting = nesting(&tree);
    assert_eq!(nesting.subqueries.len(), 1);
    assert_eq!(nesting.subqueries[0].clause, SubqueryClause::Where);
    for sql in [
        "SELECT AGG(n) AS n FROM slice.sales WHERE amount > (SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region)",
        "SELECT AGG(n) AS n FROM slice.sales WHERE amount > (SELECT AGG(m) AS m FROM slice.sales HAVING AGG(m) > 1)",
        "SELECT AGG(n) AS n FROM slice.sales WHERE amount > (SELECT AGG(m) AS m, AGG(n) AS k FROM slice.sales)",
        "SELECT AGG(n) AS n FROM slice.sales WHERE amount > (SELECT region FROM slice.sales)",
        "SELECT region, AGG(n) AS n FROM slice.sales GROUP BY region ORDER BY (SELECT AGG(m) FROM slice.sales)",
        "SELECT AGG((SELECT AGG(m) FROM slice.sales)) AS n FROM slice.sales",
    ] {
        assert_eqry_05(sql);
    }
}

#[test]
fn sqn_2_6_a_correlation_is_an_equality_conjunct_with_an_outer_reference() {
    let tree = tree(
        "SELECT region, AGG(n) AS n FROM slice.sales AS e \
         WHERE amount > (SELECT AGG(average) FROM slice.sales AS x \
         WHERE x.region = e.region AND x.channel = 'web') GROUP BY region",
    );
    let subquery = &nesting(&tree).subqueries[0];
    assert_eq!(subquery.correlations.len(), 1);
    assert_eq!(subquery.correlations[0].inner.name.text(), "region");
    assert_eq!(subquery.query.filters().len(), 1);
    assert_eqry_05(
        "SELECT AGG(n) AS n FROM slice.sales AS e \
         WHERE amount > (SELECT AGG(average) FROM slice.sales AS x WHERE x.amount > e.amount)",
    );
}

#[test]
fn sqn_2_6_a_correlated_subquery_in_select_reads_a_group_by_entry() {
    tree(
        "SELECT e.region, AGG(n) AS n, \
         (SELECT AGG(n) FROM slice.sales AS x WHERE x.region = e.region) AS c \
         FROM slice.sales AS e GROUP BY e.region",
    );
    assert_eqry_05(
        "SELECT e.region, AGG(n) AS n, \
         (SELECT AGG(n) FROM slice.sales AS x WHERE x.channel = e.channel) AS c FROM slice.sales AS e GROUP BY e.region",
    );
}

#[test]
fn sqn_2_7_a_nested_limit_needs_an_order_by() {
    let error = error(
        "SELECT t.region, AGG(s.m) AS m FROM slice.sales AS s \
         JOIN (SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region LIMIT 2) AS t \
         ON s.region = t.region GROUP BY t.region",
    );
    assert_eq!(error.code, ParseErrorCode::Eqry04, "{error}");
}

#[test]
fn sqn_2_8_the_first_failing_block_in_text_order_is_reported() {
    let error = error(
        "WITH t AS (SELECT region, SUM(AGG(m)) AS a FROM slice.sales GROUP BY region) \
         SELECT AGG(m) FROM t",
    );
    assert!(
        error.message.contains("ordinary aggregate"),
        "{}",
        error.message
    );
}

#[test]
fn sqn_4_2_order_by_an_agg_expression_that_no_item_returns_is_hidden() {
    let tree = tree(
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region ORDER BY AGG(n) DESC LIMIT 3",
    );
    assert_eq!(nesting(&tree).hidden_metrics.len(), 1);
    assert_eq!(tree.order().len(), 1);
}

#[test]
fn sqn_4_3_having_reads_agg_terms_and_group_by_entries() {
    let tree = tree(
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region \
         HAVING AGG(n) > 2 AND region <> 'north'",
    );
    assert!(nesting(&tree).having.is_some());
    assert_eqry_05(
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region HAVING channel = 'web'",
    );
    tree_without_group_by();
}

fn tree_without_group_by() {
    let tree = tree("SELECT AGG(m) AS m FROM slice.sales HAVING AGG(m) > 1");
    assert!(nesting(&tree).having.is_some());
}

/// `sql` is `EQRY-05` with a message that names `construct`.
fn assert_construct(sql: &str, construct: &str) {
    let error = error(sql);
    assert_eq!(error.code, ParseErrorCode::Eqry05, "`{sql}`: {error}");
    assert!(error.message.contains(construct), "`{sql}`: {error}");
}

#[test]
fn sqn_2_5_a_subquery_outside_select_where_and_having_is_eqry_05() {
    let subquery = "(SELECT AGG(m) FROM slice.sales)";
    for (sql, construct) in [
        (
            format!(
                "SELECT region, AGG(m) AS m FROM slice.sales AS s JOIN slice.sales AS t ON s.region = {subquery} GROUP BY region"
            ),
            "a subquery in ON",
        ),
        (
            format!("SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region, {subquery}"),
            "a subquery in GROUP BY",
        ),
        (
            format!(
                "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region ORDER BY region LIMIT {subquery}"
            ),
            "a subquery in LIMIT",
        ),
        (
            format!("SELECT AGG(m) AS m FROM slice.sales, LATERAL {subquery} AS t"),
            "LATERAL",
        ),
    ] {
        assert_construct(&sql, construct);
    }
}

#[test]
fn sqn_2_5_a_scalar_subquery_of_another_shape_is_eqry_05() {
    let outer = |inner: &str| {
        format!(
            "SELECT region, AGG(m) AS m FROM slice.sales WHERE amount > ({inner}) GROUP BY region"
        )
    };
    for (inner, construct) in [
        (
            "SELECT AGG(m) FROM slice.sales ORDER BY 1",
            "a scalar subquery with ORDER BY",
        ),
        (
            "SELECT AGG(m) FROM slice.sales LIMIT 1",
            "a scalar subquery with LIMIT",
        ),
        (
            "SELECT DISTINCT AGG(m) FROM slice.sales",
            "a scalar subquery with DISTINCT",
        ),
    ] {
        assert_construct(&outer(inner), construct);
    }
}

#[test]
fn sqn_2_1_a_malformed_with_clause_does_not_parse() {
    for sql in [
        "WITH t (SELECT region FROM slice.sales) SELECT AGG(m) AS m FROM t",
        "WITH t AS SELECT region FROM slice.sales SELECT AGG(m) AS m FROM t",
        "WITH t AS (SELECT region FROM slice.sales SELECT AGG(m) AS m FROM t",
        "SELECT region, AGG(m) AS m FROM slice.sales WHERE amount > (SELECT AGG(m) FROM slice.sales",
    ] {
        assert_eqry_05(sql);
    }
}

#[test]
fn sqn_2_4_a_qualified_star_expands_to_the_columns_of_its_cte() {
    let tree = tree(
        "WITH a AS (SELECT region, m FROM slice.sales), b AS (SELECT a.* FROM a) \
         SELECT region, AGG(m) AS m FROM b GROUP BY region",
    );
    let body = &nesting(&tree).ctes[1].query;
    assert_eq!(output_names(body), ["region", "m"]);
}

#[test]
fn sqn_2_8_text_after_a_multi_line_nested_query_keeps_its_position() {
    let sql = "SELECT t.region, AGG(t.m) AS m FROM (\nSELECT region, m FROM slice.sales \
               WHERE region IN ('é', '€', '😀')) AS t GROUP BY t.region ORDER BY 2 OFFSET 1";
    let error = error(sql);
    assert_eq!(error.code, ParseErrorCode::Eqry05, "{error}");
    assert!(error.message.contains("line 2"), "{error}");
}
