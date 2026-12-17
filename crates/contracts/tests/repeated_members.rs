//! CON-1: a JSON input document that repeats a member name in one object is not valid JSON, and
//! each reader reports it with its code for such a document (E1-2.2, SEC-3.8, CAT-9.1).

#![cfg(test)]

use menura_contracts::{AdmissionCode, IncomingContract};

const ALL: [(IncomingContract, AdmissionCode); 4] = [
    (IncomingContract::CatalogSchema, AdmissionCode::Ecat01),
    (IncomingContract::CatalogState, AdmissionCode::Wcat01),
    (IncomingContract::Query, AdmissionCode::InvalidQuery),
    (IncomingContract::SecurityContext, AdmissionCode::Esec01),
];

/// The code, pointer and line and column the reader of `contract` reports for `text`.
fn rejected(contract: IncomingContract, text: &str) -> (AdmissionCode, String, Option<(u64, u64)>) {
    let error = contract.parse_json(text).expect_err("a repeated member");
    (error.code, error.pointer, error.line_column)
}

#[test]
fn con_1_a_repeated_top_level_member_is_the_invalid_json_code_of_every_reader() {
    let text = "{\"contract\": \"a\",\n \"contract\": \"b\"}";
    for (contract, code) in ALL {
        let (found, pointer, line_column) = rejected(contract, text);
        assert_eq!((found, pointer.as_str()), (code, ""), "{contract:?}");
        assert_eq!(line_column.map(|(line, _)| line), Some(2), "{contract:?}");
    }
}

#[test]
fn con_1_a_repeated_member_at_any_depth_is_rejected() {
    let text = r#"{"a": [1, {"b": {"c": 1, "d": 2, "c": 3}}]}"#;
    for (contract, code) in ALL {
        assert_eq!(rejected(contract, text).0, code, "{contract:?}");
    }
}

#[test]
fn con_1_names_are_compared_after_unescaping() {
    let text = r#"{"time_zone": "UTC", "time\u005fzone": "UTC"}"#;
    for (contract, code) in ALL {
        assert_eq!(rejected(contract, text).0, code, "{contract:?}");
    }
}

#[test]
fn con_1_names_are_compared_code_point_by_code_point() {
    let text = r#"{"a": 1, "A": 2, "\u00e9": 3, "e\u0301": 4, "x": {"a": 5}}"#;
    for (contract, _) in ALL {
        assert!(contract.parse_json(text).is_ok(), "{contract:?}");
    }
}

#[test]
fn con_1_the_same_name_in_two_objects_is_not_repeated() {
    let text = r#"{"a": {"name": 1}, "b": [{"name": 2}, {"name": 3}]}"#;
    for (contract, _) in ALL {
        assert!(contract.parse_json(text).is_ok(), "{contract:?}");
    }
}
