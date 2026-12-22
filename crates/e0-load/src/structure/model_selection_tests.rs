//! E0B-3.2 and E0B-07: `model_name` selects one semantic model of a release-format document.

use menura_contracts::types::audit_record::OssieFormat;

use super::diagnostic::StructureCode;
use super::selection::select_model;
use super::tests::{minimal, read};
use super::validate_structure;

/// The index `select_model` returns for semantic models with the given names.
fn selected(names: &[&str], model_name: &str) -> Result<Option<usize>, StructureCode> {
    let models = names
        .iter()
        .map(|name| format!("  - {{name: '{name}', datasets: []}}\n"))
        .collect::<Vec<_>>()
        .concat();
    let document = read(format!("version: \"0.1.1\"\nsemantic_model:\n{models}").as_bytes());
    select_model(&document, Some(model_name)).map_err(|diagnostic| diagnostic.code)
}

#[test]
fn e0b_3_2_a_regular_model_name_matches_case_insensitively() {
    assert_eq!(selected(&["other", "SHOP"], "shop"), Ok(Some(1)));
    assert_eq!(selected(&["other", "shop"], "Shop"), Ok(Some(1)));
    assert_eq!(
        selected(&["other", "r\u{e9}gion"], "R\u{c9}GION"),
        Ok(Some(1))
    );
}

#[test]
fn e0b_3_2_e0b_07_names_equal_after_normalization_are_ambiguous() {
    assert_eq!(
        selected(&["shop", "SHOP"], "shop"),
        Err(StructureCode::ModelSelection)
    );
    assert_eq!(
        selected(&["shop", "\"SHOP\""], "SHOP"),
        Err(StructureCode::ModelSelection)
    );
}

#[test]
fn e0b_3_2_a_delimited_model_name_is_compared_exactly() {
    assert_eq!(selected(&["\"Shop\"", "shop"], "\"Shop\""), Ok(Some(0)));
    assert_eq!(selected(&["\"Shop\"", "shop"], "\"SHOP\""), Ok(Some(1)));
    assert_eq!(
        selected(&["\"Shop\"", "other"], "shop"),
        Err(StructureCode::ModelSelection)
    );
    assert_eq!(
        selected(&["\"Shop\"", "other"], "Shop"),
        Err(StructureCode::ModelSelection)
    );
}

#[test]
fn e0b_3_2_doubled_quotes_in_a_delimited_name_stand_for_one_quote() {
    assert_eq!(
        selected(&["other", "\"a\"\"b\""], "\"a\"\"b\""),
        Ok(Some(1))
    );
    assert_eq!(
        selected(&["other", "\"a\"\"b\""], "\"a\"\"\"\"b\""),
        Err(StructureCode::ModelSelection)
    );
}

#[test]
fn e0b_3_2_e0b_07_a_malformed_delimited_model_name_names_no_model() {
    for model_name in ["\"a\"b\"", "\"", "\"\"", "\"a"] {
        assert_eq!(
            selected(&["other", model_name], model_name),
            Err(StructureCode::ModelSelection),
            "{model_name} names no model"
        );
    }
    let document = read(minimal("").as_bytes());
    let rejected = validate_structure(&document, OssieFormat::Release, Some("\"shop"))
        .expect_err("a malformed model_name names no model");
    assert_eq!(rejected[0].code, StructureCode::ModelSelection);
    assert_eq!(rejected[0].pointer.as_str(), "/semantic_model");
}
