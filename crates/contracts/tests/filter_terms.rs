//! The `filter_terms` member of the compiled plan (PLN-1, PLN-9): absent from a document that
//! omits it, and read and written with every member of a term.

use menura_contracts::types::compiled_plan::{CompiledPlanDocument, FilterOperator};
use serde_json::{Value, json};

/// The published compiled-plan example, which has no `filter_terms`.
const EXAMPLE: &str = include_str!("../../../spec/contracts/examples/compiled-plan.example.json");

fn decode(document: &Value) -> Option<CompiledPlanDocument> {
    serde_json::from_value(document.clone()).ok()
}

fn round_trips(document: &Value) -> bool {
    decode(document)
        .and_then(|plan| serde_json::to_value(plan).ok())
        .as_ref()
        == Some(document)
}

#[test]
fn pln_1_filter_terms_are_absent_when_unread_and_written_with_their_members() {
    let document: Value = serde_json::from_str(EXAMPLE).unwrap();
    assert_eq!(decode(&document).unwrap().filter_terms, None);
    assert!(round_trips(&document));
    let term = json!({
        "objects": ["field:CUSTOMERS.EMAIL"],
        "operator": "NOT LIKE",
        "parameters": [2, 3],
        "inlined": false
    });
    let mut with_terms = document;
    with_terms["filter_terms"] = json!([term]);
    let terms = decode(&with_terms).unwrap().filter_terms.unwrap();
    assert_eq!(terms[0].operator, FilterOperator::NotLike);
    assert_eq!(terms[0].parameters, vec![2, 3]);
    assert!(round_trips(&with_terms));
}
