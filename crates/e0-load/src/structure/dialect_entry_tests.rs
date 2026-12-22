//! DEV-12: a development-line expression without `sql` and with one `ANSI_SQL` entry of
//! `nonportable_dialects` still compiles that entry, with `W0B-04` at the entry.

use menura_contracts::types::audit_record::OssieFormat;

use super::development_tests::{pair, read, summary};
use super::output::CompiledVariant;
use super::validate_structure;

/// A development-line document whose only field has the expression `expression`.
fn with_expression(expression: &str) -> String {
    format!(
        "version: 0.3.0.dev0\nname: shop\ndatasets:\n  - name: orders\n    source: shop.orders\n    fields:\n      - name: amount\n        expression: {expression}\n"
    )
}

const DIALECTS: &str = "/datasets/0/fields/0/expression/nonportable_dialects";

#[test]
fn dev_12_nonportable_ansi_001_compiles_the_entry_with_w0b_04_at_it() {
    let text = with_expression(
        "{nonportable_dialects: [{dialect: SNOWFLAKE, expression: amt}, {dialect: ANSI_SQL, expression: amount}]}",
    );
    let document = read(text.as_bytes());
    let structure =
        validate_structure(&document, OssieFormat::Development, None).expect("the model loads");
    assert_eq!(
        structure.expressions[0].variant,
        CompiledVariant::AnsiSql("amount")
    );
    assert_eq!(
        summary(&structure.warnings),
        [
            pair("W0B-01", &format!("{DIALECTS}/0")),
            pair("W0B-04", &format!("{DIALECTS}/1")),
        ]
    );
}

#[test]
fn dev_12_an_expression_with_sql_reports_no_w0b_04() {
    let text = with_expression(
        "{sql: amount, nonportable_dialects: [{dialect: ANSI_SQL, expression: amount}]}",
    );
    let document = read(text.as_bytes());
    let structure =
        validate_structure(&document, OssieFormat::Development, None).expect("the model loads");
    assert_eq!(
        structure.expressions[0].variant,
        CompiledVariant::OssieSql2026("amount")
    );
    assert!(structure.warnings.is_empty());
}

#[test]
fn dev_12_a_release_expression_reports_no_w0b_04() {
    let text = "version: \"0.1.1\"\nsemantic_model:\n  - name: shop\n    datasets:\n      - name: orders\n        source: shop.orders\n        fields:\n          - name: amount\n            expression: {dialects: [{dialect: ANSI_SQL, expression: amount}]}\n";
    let document = read(text.as_bytes());
    let structure =
        validate_structure(&document, OssieFormat::Release, None).expect("the model loads");
    assert!(structure.warnings.is_empty());
}
