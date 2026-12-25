//! CON-6.6a: the results of `compile` and `describe` write their own document and say whether
//! they are a compile error, so that a wrapper needs no match over their variants.

#![cfg(test)]

mod support;

use menura_core::{describe, description_json, document_json, plan_json};
use support::{amount_by_region, analyst, compile_default, handle};

#[test]
fn con_6_6a_a_compiled_plan_writes_the_plan_and_is_not_an_error() {
    let result = compile_default(&handle(), &amount_by_region(), &analyst());
    assert!(!result.is_error());
    let text = result.json().unwrap();
    assert_eq!(text, plan_json(&support::plan(result)).unwrap());
}

#[test]
fn con_6_6a_a_compile_error_writes_the_error_and_is_an_error() {
    let result = compile_default(&handle(), "{}", &analyst());
    assert!(result.is_error());
    let text = result.json().unwrap();
    assert_eq!(text, document_json(&support::error(result)).unwrap());
}

#[test]
fn con_6_6a_a_description_writes_the_description_and_is_not_an_error() {
    let result = describe(&handle(), analyst().as_bytes());
    assert!(!result.is_error());
    let menura_core::DescribeResult::Description(document) = &result else {
        panic!("expected a description, got {result:?}");
    };
    assert_eq!(result.json().unwrap(), description_json(document).unwrap());
}

#[test]
fn con_6_6a_a_describe_error_writes_the_error_and_is_an_error() {
    let result = describe(&handle(), b"{}");
    assert!(result.is_error());
    let menura_core::DescribeResult::Error(error) = &result else {
        panic!("expected a compile error, got {result:?}");
    };
    assert_eq!(result.json().unwrap(), document_json(error).unwrap());
}
