//! The structure of a development-line dataset `source` at the tracked commit: a non-empty
//! string or a table source object (OSS-5.5, OSS-5.6, OSS-5.7).

use menura_contracts::types::audit_record::OssieFormat;

use super::development_tests::{errors, pair, read};
use super::validate_structure;

const SOURCE: &str = "/datasets/0/source";

/// A development-line document whose only dataset has `source` written as `source`.
fn with_source(source: &str) -> String {
    format!(
        "version: 0.3.0.dev0\nname: shop\ndatasets:\n  - name: orders\n    source: {source}\n    fields:\n      - name: amount\n        expression: {{sql: amount}}\n"
    )
}

fn source_errors(source: &str) -> Vec<(&'static str, String)> {
    errors(&with_source(source), OssieFormat::Development)
}

#[test]
fn oss_5_6_a_table_source_object_is_valid() {
    for source in [
        "{kind: table, identifier: [main, orders]}",
        "{kind: table, identifier: [main, \"a.b\"]}",
        "\"main.orders\"",
    ] {
        let document = read(with_source(source).as_bytes());
        assert!(
            validate_structure(&document, OssieFormat::Development, None).is_ok(),
            "{source}"
        );
    }
}

#[test]
fn oss_5_5_source_number_001_is_one_wrong_type() {
    assert_eq!(source_errors("5"), [pair("E0B-03", SOURCE)]);
}

#[test]
fn oss_5_5_source_empty_002_is_a_wrong_type() {
    assert_eq!(source_errors("\"\""), [pair("E0B-03", SOURCE)]);
}

#[test]
fn oss_5_5_source_no_kind_003_reports_each_missing_member_once() {
    let document = read(with_source("{}").as_bytes());
    let found = validate_structure(&document, OssieFormat::Development, None)
        .expect_err("the source has no kind");
    let codes: Vec<_> = found
        .iter()
        .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.pointer.to_string()))
        .collect();
    assert_eq!(codes, [pair("E0B-02", SOURCE), pair("E0B-02", SOURCE)]);
    assert!(found[0].message.contains("`kind`"), "{}", found[0].message);
    assert!(
        found[1].message.contains("`identifier`"),
        "{}",
        found[1].message
    );
}

#[test]
fn oss_5_5_source_extra_004_is_a_property_not_allowed() {
    assert_eq!(
        source_errors("{kind: table, identifier: [t], schema: x}"),
        [pair("E0B-04", &format!("{SOURCE}/schema"))]
    );
}

#[test]
fn oss_5_5_identifier_empty_005_is_an_empty_list() {
    assert_eq!(
        source_errors("{kind: table, identifier: []}"),
        [pair("E0B-06", &format!("{SOURCE}/identifier"))]
    );
}

#[test]
fn oss_5_5_identifier_part_empty_006_is_a_wrong_type() {
    assert_eq!(
        source_errors("{kind: table, identifier: [\"\"]}"),
        [pair("E0B-03", &format!("{SOURCE}/identifier/0"))]
    );
}

#[test]
fn oss_5_7_source_kind_query_001_is_outside_the_enumeration_only() {
    assert_eq!(
        source_errors("{kind: query, identifier: [t]}"),
        [pair("E0B-05", &format!("{SOURCE}/kind"))]
    );
}
