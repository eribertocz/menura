//! The `filter_terms` member of the compiled plan (PLN-1, PLN-9): absent from a document that
//! omits it, and read and written with every member of a term.

use menura_contracts::types::compiled_plan::{CompiledPlanDocument, FilterOperator};
use serde_json::{Value, json};

/// A compiled plan as a compiler before contract 1.5.0 wrote it: every member but
/// `filter_terms` (PLN-1). The test builds it, so it does not depend on the published example.
fn plan_without_filter_terms() -> Value {
    let digest = |letter: char| letter.to_string().repeat(64);
    json!({
        "contract": "menura.compiled_plan",
        "contract_version": "1.4.0",
        "producer": {
            "compiler_version": "1.5.0",
            "ossie_normative": "0.1.1",
            "ossie_tracked_commit": "d4a0393",
            "tzdata_version": "2026a"
        },
        "dialect": "duckdb",
        "data_source": "warehouse:gold",
        "sql": "SELECT \"region\" FROM \"menura_1_project\"",
        "parameters": [
            {"position": 1, "logical_type": {"kind": "text"}, "value": "NORTH"}
        ],
        "result_schema": [
            {
                "name": "region",
                "role": "dimension",
                "logical_type": {"kind": "text"},
                "physical_type": "VARCHAR",
                "nullable": true
            }
        ],
        "cache_key": {
            "key": digest('a'),
            "plan_hash": digest('b'),
            "security_fingerprint": digest('c'),
            "data_versions": null
        },
        "limits": {"timeout_ms": 30000, "max_rows": null},
        "lineage": [
            {
                "output": "region",
                "model_inputs": ["field:customers.region"],
                "physical_inputs": [{"source": "sales.dim_customer", "column": "region"}],
                "summary": null,
                "security_policies": []
            }
        ],
        "explanation": [],
        "warnings": []
    })
}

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
    let document = plan_without_filter_terms();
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
