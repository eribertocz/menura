//! Set operators (SQN-5.1, SQN-4.9): the operations a query is made of and the block that
//! returns their result.

use menura_representations::logical_plan::SetOperator;
use menura_representations::query_tree::{NestedRelation, QueryTree, SetOperationQuery};

use super::{assert_eqry_05, error, output_names, tree};
use crate::error::ParseErrorCode;

/// The set operation that the block `tree` returns.
fn operation(tree: &QueryTree) -> &SetOperationQuery {
    match tree.nesting().map(|nesting| nesting.relations.as_slice()) {
        Some([Some(NestedRelation::SetOperation(operation))]) => operation,
        other => panic!("expected a set operation, got {other:?}"),
    }
}

#[test]
fn sqn_5_1_intersect_binds_tighter_than_union_and_except() {
    let tree = tree(
        "SELECT region FROM slice.sales UNION ALL SELECT region FROM slice.sales \
         INTERSECT SELECT region FROM slice.targets EXCEPT ALL SELECT region FROM slice.sales",
    );
    let outer = operation(&tree);
    assert_eq!((outer.operator, outer.all), (SetOperator::Except, true));
    let left = operation(&outer.left);
    assert_eq!((left.operator, left.all), (SetOperator::Union, true));
    let intersect = operation(&left.right);
    assert_eq!(
        (intersect.operator, intersect.all),
        (SetOperator::Intersect, false)
    );
    assert!(
        outer
            .right
            .nesting()
            .is_some_and(|nesting| nesting.unaggregated)
    );
}

#[test]
fn sqn_5_1_parentheses_group_operands_and_keep_their_order_and_limit() {
    let tree = tree(
        "SELECT region FROM slice.sales UNION DISTINCT (SELECT region FROM slice.targets \
         UNION SELECT region FROM slice.sales ORDER BY region LIMIT 2) ORDER BY 1",
    );
    let outer = operation(&tree);
    assert_eq!((outer.operator, outer.all), (SetOperator::Union, false));
    assert!(outer.right.limit().is_some());
    assert_eq!(output_names(&tree), ["region"]);
    assert_eq!(tree.order().len(), 1);
}

#[test]
fn sqn_5_2_the_result_has_the_output_names_of_the_first_operand() {
    let tree = tree(
        "SELECT region AS r, AGG(sale_count) AS n FROM slice.sales GROUP BY region \
         UNION ALL SELECT region, AGG(sale_count) AS total FROM slice.sales GROUP BY region",
    );
    assert_eq!(output_names(&tree), ["r", "n"]);
}

#[test]
fn sqn_4_9_a_set_operation_orders_by_output_names_and_positions_only() {
    assert_eqry_05(
        "SELECT region FROM slice.sales UNION SELECT region FROM slice.targets \
         ORDER BY UPPER(region)",
    );
    let failure = error(
        "SELECT region FROM slice.sales ORDER BY region UNION SELECT region FROM slice.targets",
    );
    assert!(failure.message.contains("in parentheses"), "{failure}");
}

#[test]
fn sqn_2_5_a_scalar_subquery_with_a_set_operator_is_rejected() {
    assert_eqry_05(
        "SELECT region, (SELECT AGG(sale_count) AS n FROM slice.sales UNION \
         SELECT AGG(sale_count) AS n FROM slice.sales) AS s FROM slice.targets",
    );
}

#[test]
fn sqn_5_1_an_operand_with_limit_outside_parentheses_or_a_missing_operand_is_eqry_05() {
    for sql in [
        "SELECT region FROM slice.sales LIMIT 3 UNION SELECT region FROM slice.targets",
        "SELECT region FROM slice.sales UNION",
        "SELECT region FROM slice.sales UNION ALL UNION SELECT region FROM slice.targets",
    ] {
        let error = error(sql);
        assert!(error.message.contains("does not parse"), "{error}");
        assert_eqry_05(sql);
    }
}

#[test]
fn sqn_5_2_only_the_items_of_the_first_operand_need_an_alias() {
    let parsed = tree(
        "SELECT 'a' AS label, AGG(m) AS m FROM slice.sales UNION ALL \
         SELECT 'b', AGG(m) FROM slice.sales UNION ALL (SELECT 'c', AGG(m) FROM slice.sales \
         UNION ALL SELECT 'd', AGG(m) FROM slice.sales)",
    );
    assert_eq!(output_names(&parsed), ["label", "m"]);
    for sql in [
        "SELECT 'a', AGG(m) AS m FROM slice.sales UNION ALL SELECT 'b' AS label, AGG(m) AS m \
         FROM slice.sales",
        "(SELECT 'a', AGG(m) AS m FROM slice.sales UNION ALL SELECT 'b' AS label, AGG(m) AS m \
         FROM slice.sales) UNION ALL SELECT 'c' AS label, AGG(m) AS m FROM slice.sales",
    ] {
        let error = error(sql);
        assert_eq!(error.code, ParseErrorCode::Eqry13, "`{sql}`: {error}");
    }
}
