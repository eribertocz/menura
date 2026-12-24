//! Tests of the runtime errors of semi-additive metrics (E6-4.6b, ADD-7): the message of each
//! code names the metric; how a dialect raises it is the dialect's to test.

use menura_model::internal_model::NormalizedName;

use super::AdditivityCondition;

fn message(condition: AdditivityCondition, metric: &str) -> String {
    condition.message(&NormalizedName::new(metric))
}

#[test]
fn radd_01_to_04_each_message_names_the_metric() {
    let expected = [
        "RADD-01: missing: error and an expected entity has no row in metric BALANCE",
        "RADD-02: unexpected: error and an unexpected row exists in metric BALANCE",
        "RADD-03: nulls: error and a NULL value exists in metric BALANCE",
        "RADD-04: on_stale: error and a carried value is too old in metric BALANCE",
    ];
    for (condition, text) in AdditivityCondition::ALL.into_iter().zip(expected) {
        assert_eq!(message(condition, "BALANCE"), text);
    }
}

#[test]
fn e6_4_6b_the_texts_sort_in_code_order() {
    let texts: Vec<String> = AdditivityCondition::ALL
        .into_iter()
        .map(|condition| message(condition, "O'BRIEN STOCK"))
        .collect();
    let mut sorted = texts.clone();
    sorted.sort();
    assert_eq!(texts, sorted);
}
