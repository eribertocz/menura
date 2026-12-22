//! E0B-3.2 and E0B-07: `model_name` names the only model of a development-format document.

use menura_contracts::types::audit_record::OssieFormat;

use super::development_tests::{pair, read, summary, with_sql};
use super::validate_structure;

#[test]
fn e0b_07_model_name_must_name_the_development_model() {
    let document = read(with_sql("").as_bytes());
    assert!(validate_structure(&document, OssieFormat::Development, Some("shop")).is_ok());
    let rejected = validate_structure(&document, OssieFormat::Development, Some("other"))
        .expect_err("names no model");
    assert_eq!(summary(&rejected), [pair("E0B-07", "")]);
}

#[test]
fn e0b_3_2_model_name_is_matched_as_an_identifier() {
    let regular = read(with_sql("").as_bytes());
    for model_name in ["shop", "SHOP", "Shop", "\"SHOP\""] {
        assert!(
            validate_structure(&regular, OssieFormat::Development, Some(model_name)).is_ok(),
            "{model_name} names the model shop"
        );
    }
    let rejected = validate_structure(&regular, OssieFormat::Development, Some("\"shop\""))
        .expect_err("a delimited name is compared exactly with the normalized SHOP");
    assert_eq!(summary(&rejected), [pair("E0B-07", "")]);

    let delimited = read(
        with_sql("")
            .replace("name: shop", "name: '\"Shop\"'")
            .as_bytes(),
    );
    assert!(validate_structure(&delimited, OssieFormat::Development, Some("\"Shop\"")).is_ok());
    for model_name in ["shop", "SHOP", "Shop"] {
        let rejected = validate_structure(&delimited, OssieFormat::Development, Some(model_name))
            .expect_err("a regular name never matches the delimited Shop");
        assert_eq!(summary(&rejected), [pair("E0B-07", "")]);
    }
}

#[test]
fn e0b_3_2_e0b_07_a_malformed_delimited_model_name_names_no_development_model() {
    for model_name in ["\"a\"b\"", "\"", "\"\"", "\"a"] {
        let document = read(
            with_sql("")
                .replace("name: shop", &format!("name: '{model_name}'"))
                .as_bytes(),
        );
        let rejected = validate_structure(&document, OssieFormat::Development, Some(model_name))
            .expect_err("a malformed model_name names no model");
        assert_eq!(summary(&rejected), [pair("E0B-07", "")], "{model_name}");
    }
}
