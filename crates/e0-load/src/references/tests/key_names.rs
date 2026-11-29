//! The names of a key (E0D-2, E0D-3.1, DEV-2, OSS-5.1): a `primary_key` or `unique_keys` entry
//! that names a field twice is `E0D-01`, at the later name, in both formats; a `unique_keys`
//! entry that restates `primary_key` or an earlier entry is `W0D-02`, at the entry.

use super::*;
use crate::references::ReferenceCode;

/// A release-format document with the dataset `orders`, whose fields are `order_id`,
/// `customer_id` and `amount`, with `keys`, the key members written in the YAML flow style.
fn release(keys: &str) -> String {
    document(
        &format!(
            "{{name: orders, source: shop.orders, {keys}, fields: [\
             {{name: order_id, expression: {{dialects: [{{dialect: ANSI_SQL, expression: order_id}}]}}}}, \
             {{name: customer_id, expression: {{dialects: [{{dialect: ANSI_SQL, expression: customer_id}}]}}}}, \
             {{name: amount, expression: {{dialects: [{{dialect: ANSI_SQL, expression: amount}}]}}}}]}}"
        ),
        "",
    )
}

/// The same dataset in the development-line format.
fn development(keys: &str) -> String {
    format!(
        "version: \"0.3.0.dev0\"\nname: shop\ndatasets:\n  - {{name: orders, source: shop.orders, {keys}, \
         fields: [{{name: order_id, expression: {{sql: order_id}}}}, \
         {{name: customer_id, expression: {{sql: customer_id}}}}, \
         {{name: amount, expression: {{sql: amount}}}}]}}\n"
    )
}

fn release_result(keys: &str) -> Result<References, ReferenceRejection> {
    resolve((&release(keys), CATALOG))
}

fn development_result(keys: &str) -> Result<References, ReferenceRejection> {
    resolve_with(
        (&development(keys), CATALOG),
        OssieFormat::Development,
        None,
    )
}

const DEVELOPMENT_ORDERS: &str = "/datasets/0";

#[test]
fn e0d_3_1_dev_2_a_key_that_names_a_field_twice_is_e0d_01() {
    for (keys, pointer) in [
        ("primary_key: [order_id, ORDER_ID]", "primary_key/1"),
        ("primary_key: [order_id, order_id]", "primary_key/1"),
        ("primary_key: [order_id, '\"ORDER_ID\"']", "primary_key/1"),
        (
            "primary_key: [order_id], unique_keys: [[customer_id, amount, Customer_Id]]",
            "unique_keys/0/2",
        ),
    ] {
        let rejection = release_result(keys).expect_err("the model is rejected");
        assert_eq!(
            summary(&rejection.errors),
            [pair("E0D-01", &format!("{ORDERS}/{pointer}"))],
            "{keys}"
        );
        assert_eq!(rejection.errors[0].code.load_code(), "E0D-01");
        assert!(
            rejection.errors[0]
                .message
                .contains("names each field once")
        );
    }
}

#[test]
fn e0d_3_1_oss_5_1_a_development_key_that_names_a_field_twice_is_e0d_01() {
    for (keys, pointer) in [
        ("primary_key: [order_id, order_id]", "primary_key/1"),
        ("primary_key: [order_id, Order_Id]", "primary_key/1"),
        (
            "primary_key: [order_id], unique_keys: [[customer_id, customer_id]]",
            "unique_keys/0/1",
        ),
    ] {
        let rejection = development_result(keys).expect_err("the model is rejected");
        assert_eq!(
            summary(&rejection.errors),
            [pair("E0D-01", &format!("{DEVELOPMENT_ORDERS}/{pointer}"))],
            "{keys}"
        );
    }
}

#[test]
fn e0d_3_1_each_name_after_the_first_is_reported() {
    let rejection = release_result("primary_key: [order_id, ORDER_ID, Order_Id]")
        .expect_err("the model is rejected");
    assert_eq!(
        summary(&rejection.errors),
        [
            pair("E0D-01", &format!("{ORDERS}/primary_key/1")),
            pair("E0D-01", &format!("{ORDERS}/primary_key/2")),
        ]
    );
}

#[test]
fn e0d_2_each_key_is_its_own_scope() {
    let keys =
        "primary_key: [order_id], unique_keys: [[order_id, customer_id], [customer_id, amount]]";
    assert_eq!(release_result(keys), Ok(References::default()));
    assert_eq!(development_result(keys), Ok(References::default()));
    let distinct = "primary_key: [amount, '\"amount\"']";
    assert!(
        release_result(distinct).is_ok(),
        "a regular and a delimited name of another spelling differ"
    );
}

#[test]
fn e0d_3_1_w0d_02_a_unique_key_that_restates_another_key_warns() {
    let keys = "primary_key: [order_id], unique_keys: [[customer_id, amount], [ORDER_ID], \
                [Amount, CUSTOMER_ID], [order_id, amount]]";
    for (result, dataset) in [
        (release_result(keys), ORDERS),
        (development_result(keys), DEVELOPMENT_ORDERS),
    ] {
        let references = result.expect("the model loads");
        assert_eq!(
            summary(&references.warnings),
            [
                pair("W0D-02", &format!("{dataset}/unique_keys/1")),
                pair("W0D-02", &format!("{dataset}/unique_keys/2")),
            ]
        );
        assert!(
            references
                .warnings
                .iter()
                .all(|warning| warning.code.load_code() == ReferenceCode::RESTATED_KEY_WARNING)
        );
        assert!(references.unusable.is_empty());
    }
}

#[test]
fn e0d_3_1_w0d_02_one_warning_for_an_entry_that_restates_several_keys() {
    let keys = "primary_key: [order_id], unique_keys: [[order_id], [ORDER_ID]]";
    let references = release_result(keys).expect("the model loads");
    assert_eq!(
        summary(&references.warnings),
        [
            pair("W0D-02", &format!("{ORDERS}/unique_keys/0")),
            pair("W0D-02", &format!("{ORDERS}/unique_keys/1")),
        ]
    );
    assert!(references.warnings[1].message.contains("restates"));
}

#[test]
fn e0d_3_1_w0d_02_is_located_at_the_entry() {
    let document = development("primary_key: [order_id], unique_keys: [[order_id]]");
    let references = resolve_with((&document, CATALOG), OssieFormat::Development, None)
        .expect("the model loads");
    let line = document
        .lines()
        .position(|line| line.contains("unique_keys"))
        .expect("the document has unique_keys");
    let column = document
        .lines()
        .nth(line)
        .and_then(|text| text.find("[[order_id]]"))
        .expect("the entry is written");
    let location = references.warnings[0].location;
    assert_eq!(
        (location.line, location.column),
        (line + 1, column + 2),
        "the location of the entry, one past the outer bracket"
    );
}

#[test]
fn e0d_3_1_an_entry_rejected_with_e0d_01_is_not_tested_for_w0d_02() {
    let keys = "primary_key: [order_id], unique_keys: [[order_id, ORDER_ID]]";
    for (result, dataset) in [
        (release_result(keys), ORDERS),
        (development_result(keys), DEVELOPMENT_ORDERS),
    ] {
        let rejection = result.expect_err("the model is rejected");
        assert_eq!(
            summary(&rejection.errors),
            [pair("E0D-01", &format!("{dataset}/unique_keys/0/1"))]
        );
        assert!(rejection.warnings.is_empty(), "{:?}", rejection.warnings);
    }
}
