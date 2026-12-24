//! The applicable set computed once (E4-6.13) and the row-policy check between E5 and E6
//! (E5-6.1), over models of the conformance suite.
#![cfg(test)]

mod support;

use menura_core::{CompileOptions, CompileResult, Handle, LoadOptions, compile};
use support::{handle_with, plan, query};

/// A model of the conformance suite, with its catalog schema and catalog state.
macro_rules! conformance {
    ($name:literal) => {
        (
            include_str!(concat!(
                "../../../conformance/models/",
                $name,
                "/model.yaml"
            )),
            include_str!(concat!(
                "../../../conformance/models/",
                $name,
                "/catalog-schema.json"
            )),
        )
    };
}

/// A security context of a model of the conformance suite.
macro_rules! context {
    ($name:literal, $file:literal) => {
        include_str!(concat!(
            "../../../conformance/models/",
            $name,
            "/contexts/",
            $file
        ))
    };
}

fn handle_of((model, catalog_schema): (&str, &str), state: Option<&str>) -> Handle {
    handle_with(model, catalog_schema, state, &LoadOptions::default())
}

fn compile_audited(handle: &Handle, query: &str, context: &str) -> menura_core::Compilation {
    let mut options = CompileOptions::default();
    options.audit = true;
    compile(handle, query.as_bytes(), context.as_bytes(), &options)
}

#[test]
fn e4_6_13_one_set() {
    let handle = handle_of(conformance!("e4-no-grant"), None);
    let compilation = compile_audited(
        &handle,
        &query(
            r#"{"dimensions": ["customers.segment"],
                "metrics": [{"metric": "order_count", "alias": "order_count"}]}"#,
        ),
        context!("e4-no-grant", "guest.json"),
    );
    let audit = compilation.audit.expect("an audit record");
    let compiled = plan(compilation.result);

    let applicable = vec!["CUSTOMERS.KNOWN_SEGMENT".to_owned()];
    for lineage in &compiled.lineage {
        assert_eq!(lineage.security_policies, applicable, "{}", lineage.output);
    }
    assert_eq!(audit.row_policies, applicable);
    let explained: Vec<&str> = compiled
        .explanation
        .iter()
        .filter(|decision| decision.code.as_deref() == Some("E4-6.10"))
        .filter_map(|decision| decision.subject.as_deref())
        .collect();
    assert_eq!(
        explained,
        [
            "policy:CUSTOMERS.clerk_scope",
            "policy:CUSTOMERS.known_segment",
            "policy:CUSTOMERS.manager_scope"
        ],
        "under no grant the explanation also names the role-scoped policies (E4-6.13)"
    );
}

#[test]
fn e5_6_1_every_rewrite_of_e5_passes_the_check() {
    let fold = handle_of(conformance!("e5-fold-constants"), None);
    let by_segment = query(
        r#"{"dimensions": ["customers.segment"],
            "metrics": [{"metric": "order_count", "alias": "order_count"},
                        {"metric": "total_amount", "alias": "total_amount"}]}"#,
    );
    for context in [
        context!("e5-fold-constants", "guest.json"),
        context!("e5-fold-constants", "clerk.json"),
    ] {
        assert_plan(&fold, &by_segment, context);
    }
    let (model, schema) = conformance!("e5-summary-selection");
    let summaries = handle_with(
        model,
        schema,
        Some(include_str!(
            "../../../conformance/models/e5-summary-selection/catalog-state.json"
        )),
        &LoadOptions::default(),
    );
    let by_month = query(
        r#"{"dimensions": ["orders.order_date"],
            "metrics": [{"metric": "total_amount", "alias": "total_amount"},
                        {"metric": "order_count", "alias": "order_count"}],
            "nonportable_extensions": [{"vendor_name": "COMMON", "data": {"namespace": "menura",
              "version": 1, "time_grains": [{"dimension": "orders.order_date",
              "grain": "month"}]}}]}"#,
    );
    assert_plan(
        &summaries,
        &by_month,
        context!("e5-summary-selection", "north.json"),
    );
    let merge = handle_of(conformance!("e5-merge-scans"), None);
    assert_plan(
        &merge,
        &query(
            r#"{"dimensions": ["customers.category"],
                "metrics": [{"metric": "total_paid", "alias": "total_paid"},
                            {"metric": "last_global", "alias": "last_global"}]}"#,
        ),
        context!("e5-merge-scans", "analyst.json"),
    );
}

/// Asserts that `query` compiles to a plan, never `E_INTERNAL`.
fn assert_plan(handle: &Handle, query: &str, context: &str) {
    match compile_audited(handle, query, context).result {
        CompileResult::Plan(_) => {}
        CompileResult::Error(error) => panic!("{:?}", error.errors),
        _ => panic!("unexpected variant"),
    }
}

/// The model `e5-summary-join` with a role-scoped policy on `sales` that grants only the role
/// `manager`, so the branch of `analyst` folds (E5-3.6), and a policy on `customers`, so the
/// home rows of `sales` carry a propagation `SemiJoin` (E4-6.5).
fn summary_join_with_policies() -> String {
    let (model, _) = conformance!("e5-summary-join");
    let sales_access = r#""access": {"mode": "roles", "roles": ["analyst"]}}'
      - name: customers"#;
    let customers_access = r#""access": {"mode": "roles", "roles": ["analyst"]}}'
      - name: sales_by_customer_day"#;
    model
        .replace(
            r#""roles": ["analyst"], "attributes": []"#,
            r#""roles": ["analyst", "manager"], "attributes": []"#,
        )
        .replacen(
            sales_access,
            &sales_access.replacen(
                "}}'",
                r#"}, "row_access": [{"name": "managers", "condition": "TRUE", "roles": ["manager"]}]}'"#,
                1,
            ),
            1,
        )
        .replacen(
            customers_access,
            &customers_access.replacen(
                "}}'",
                r#"}, "row_access": [{"name": "segment_a", "condition": "segment = ''A''"}]}'"#,
                1,
            ),
            1,
        )
}

#[test]
fn e5_6_1_a_folded_summary_branch_passes_the_check() {
    let (_, schema) = conformance!("e5-summary-join");
    let model = summary_join_with_policies();
    assert!(model.contains("segment_a") && model.contains("\"managers\""));
    let handle = handle_with(
        &model,
        schema,
        Some(include_str!(
            "../../../conformance/models/e5-summary-join/catalog-state.json"
        )),
        &LoadOptions::default(),
    );
    let by_month = query(
        r#"{"dimensions": ["sales.sold_on"],
            "metrics": [{"metric": "total_amount", "alias": "total_amount"}],
            "nonportable_extensions": [{"vendor_name": "COMMON", "data": {"namespace": "menura",
              "version": 1, "time_grains": [{"dimension": "sales.sold_on",
              "grain": "month"}]}}]}"#,
    );
    let compilation = compile_audited(
        &handle,
        &by_month,
        context!("e5-summary-join", "analyst.json"),
    );
    let compiled = plan(compilation.result);
    let applied: Vec<&str> = compiled
        .explanation
        .iter()
        .filter(|decision| decision.decision == "applied")
        .filter_map(|decision| decision.code.as_deref())
        .collect();
    assert!(
        applied.contains(&"E5-3.5") && applied.contains(&"E5-3.6"),
        "E5-3.5 uses the summary, then E5-3.6 folds its branch: {applied:?}"
    );
}
