//! Unit tests of the removal of unused joins (E5-3.1, E5-3.1a, E5-3.7, E5-3.8).

mod plans;

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_model::explanation::Subject;
use menura_model::expression::{BinaryOperator, Expression, Literal};
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{
    JoinCondition, Operation, PlanNode, PolicyNames, RowPolicyOperation, SemiJoinOperation,
    SortItem,
};
use menura_representations::names::ColumnName;
use menura_representations::non_empty::NonEmpty;

use crate::explanation::rewrite_entries;
use plans::{
    CUSTOMERS, REGIONS, aggregate, applied, assert_kept, branch_without_joins, deduplicate, filter,
    home_scan, join, join_customers, join_regions, joined_scan, metric_branch, names, origin,
    reference, run, schema, sum,
};

#[test]
fn e5_3_1_one_unused_join_is_removed_and_the_used_one_is_kept() {
    let customers = join_customers(home_scan(true));
    let plan = metric_branch(
        join(
            customers,
            joined_scan("PRODUCTS", "ORDERS_TO_PRODUCTS.", &["CUSTOMER_ID"]),
            "ORDERS_TO_PRODUCTS",
            "CUSTOMER_ID",
            "ORDERS_TO_PRODUCTS.CUSTOMER_ID",
            "ORDERS_TO_PRODUCTS.",
        ),
        &["ORDERS_TO_PRODUCTS.CUSTOMER_ID"],
    );
    let expected = metric_branch(
        join(
            home_scan(true),
            joined_scan("PRODUCTS", "ORDERS_TO_PRODUCTS.", &["CUSTOMER_ID"]),
            "ORDERS_TO_PRODUCTS",
            "CUSTOMER_ID",
            "ORDERS_TO_PRODUCTS.CUSTOMER_ID",
            "ORDERS_TO_PRODUCTS.",
        ),
        &["ORDERS_TO_PRODUCTS.CUSTOMER_ID"],
    );

    let (rewritten, records) = run(plan);

    assert_eq!(rewritten, expected);
    assert_eq!(records, vec![applied(&[0, 0, 0])]);
}

#[test]
fn e5_3_1a_a_chain_of_two_unused_joins_is_removed_whole() {
    let plan = metric_branch(join_regions(join_customers(home_scan(true))), &["AMOUNT"]);

    let (rewritten, records) = run(plan);

    assert_eq!(
        rewritten,
        branch_without_joins(home_scan(false), &["AMOUNT"])
    );
    assert_eq!(records, vec![applied(&[0, 0, 0]), applied(&[0, 0])]);
}

#[test]
fn pln_7_3_the_entries_of_a_removed_chain_are_in_path_order() {
    let plan = metric_branch(join_regions(join_customers(home_scan(true))), &["AMOUNT"]);

    let (_, records) = run(plan.clone());
    let subjects: Vec<Subject> = rewrite_entries(&records, &plan)
        .into_iter()
        .map(|entry| entry.subject)
        .collect();

    assert_eq!(
        subjects,
        [
            Subject::Relationship(NormalizedName::new("ORDERS_TO_CUSTOMERS")),
            Subject::Relationship(NormalizedName::new("CUSTOMERS_TO_REGIONS")),
        ]
    );
}

#[test]
fn e5_3_1a_a_join_read_only_by_the_condition_of_another_join_is_kept() {
    let key = format!("{REGIONS}NAME");
    let plan = metric_branch(join_regions(join_customers(home_scan(true))), &[&key]);
    let (rewritten, records) = run(plan.clone());

    assert_eq!(rewritten, plan);
    assert!(records.is_empty());
}

#[test]
fn e5_3_1a_a_join_read_by_a_query_filter_is_kept() {
    let predicate = Expression::Binary {
        operator: BinaryOperator::Equal,
        left: Box::new(reference(&format!("{CUSTOMERS}SEGMENT"))),
        right: Box::new(Expression::Literal(Literal::Text("A".to_owned()))),
    };
    let plan = metric_branch(
        filter(join_customers(home_scan(true)), predicate),
        &["AMOUNT"],
    );

    assert_kept(&plan, &[0, 0, 0]);
}

#[test]
fn e5_3_1a_a_join_read_only_by_the_date_range_predicate_is_kept() {
    let predicate = Expression::Between {
        operand: Box::new(reference(&format!("{CUSTOMERS}SEGMENT"))),
        low: Box::new(Expression::Literal(Literal::Text("A".to_owned()))),
        high: Box::new(Expression::Literal(Literal::Text("Z".to_owned()))),
        negated: false,
    };
    let plan = metric_branch(
        filter(join_customers(home_scan(true)), predicate),
        &["AMOUNT"],
    );

    assert_kept(&plan, &[0, 0, 0]);
}

#[test]
fn e5_3_1a_a_join_read_by_an_aggregate_key_is_kept() {
    let key = format!("{CUSTOMERS}SEGMENT");
    let plan = metric_branch(join_customers(home_scan(true)), &[&key]);

    assert_kept(&plan, &[0, 0]);
}

#[test]
fn e5_3_1a_a_join_read_by_a_component_is_kept() {
    let component = sum(&format!("{CUSTOMERS}SEGMENT"));
    let plan = aggregate(
        deduplicate(join_customers(home_scan(true)), Vec::new()),
        &[],
        vec![component],
    );

    assert_kept(&plan, &[0, 0]);
}

#[test]
fn e5_3_1a_a_join_read_by_an_order_by_column_is_kept() {
    let branch = metric_branch(join_customers(home_scan(true)), &["AMOUNT"]);
    let columns = names(&branch);
    let plan = PlanNode::new(
        Operation::Sort {
            input: Box::new(branch),
            items: vec![SortItem {
                column: ColumnName::new(&format!("{CUSTOMERS}SEGMENT")),
                direction: Direction::Asc,
                nulls: NullsOrder::Last,
            }],
        },
        schema(&columns),
        origin(),
    )
    .expect("a valid plan node");

    assert_kept(&plan, &[0, 0, 0]);
}

#[test]
fn e5_3_1a_the_last_join_goes_with_its_deduplicate_and_the_row_identity() {
    let plan = metric_branch(join_customers(home_scan(true)), &["AMOUNT"]);

    let (rewritten, records) = run(plan);

    assert_eq!(
        rewritten,
        branch_without_joins(home_scan(false), &["AMOUNT"])
    );
    assert!(rewritten.is_simple_plan());
    assert_eq!(records, vec![applied(&[0, 0])]);
}

#[test]
fn e5_3_7_the_semi_joins_and_filters_of_row_policies_are_kept() {
    let related = joined_scan("CUSTOMERS", "", &["CUSTOMER_ID"]);
    let home = |with_identity: bool| {
        let scan = home_scan(with_identity);
        let columns = names(&scan);
        let policy = PlanNode::new(
            Operation::RowPolicy(RowPolicyOperation::new(
                scan,
                NormalizedName::new("ORDERS"),
                PolicyNames::default(),
                Expression::Literal(Literal::Boolean(true)),
            )),
            schema(&columns),
            origin(),
        )
        .expect("a valid plan node");
        PlanNode::new(
            Operation::SemiJoin(SemiJoinOperation::new(
                policy,
                NormalizedName::new("ORDERS_TO_CUSTOMERS"),
                NonEmpty::one(JoinCondition {
                    left: ColumnName::new("CUSTOMER_ID"),
                    right: ColumnName::new("CUSTOMER_ID"),
                }),
                None,
                related.clone(),
                std::sync::Arc::new(related.clone()),
            )),
            schema(&columns),
            origin(),
        )
        .expect("a valid plan node")
    };
    let plan = metric_branch(join_customers(home(true)), &["AMOUNT"]);

    let (rewritten, records) = run(plan);

    assert_eq!(rewritten, branch_without_joins(home(false), &["AMOUNT"]));
    assert_eq!(records, vec![applied(&[0, 0])]);
}

#[test]
fn e5_3_1_a_plan_without_joins_is_unchanged_and_unrecorded() {
    let plan = branch_without_joins(home_scan(false), &["AMOUNT"]);

    let (rewritten, records) = run(plan.clone());

    assert_eq!(rewritten, plan);
    assert!(records.is_empty());
}
