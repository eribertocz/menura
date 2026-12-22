//! MDL-2.6: the query's extension entry uses `vendor_name: MENURA`; the deprecated `COMMON` is
//! read the same way and reports `WQRY-03` at its `vendor_name`, after every `WQRY-01`.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use serde_json::json;
use support::{accepted, extension_data, with_extension};

#[cfg(test)]
fn warnings(document: &serde_json::Value) -> Vec<(&'static str, String)> {
    accepted(document)
        .warnings
        .iter()
        .map(|warning| (warning.code(), warning.pointer.clone()))
        .collect()
}

#[test]
fn mdl_2_6_query_vendor_menura_006_reports_no_warning() {
    let document = with_extension(&extension_data(&json!({ "limit": 1 })));
    assert!(warnings(&document).is_empty());
}

#[test]
fn mdl_2_6_query_vendor_common_005_is_wqry_03_at_the_vendor_name() {
    let mut document = with_extension(&extension_data(&json!({ "limit": 1 })));
    document["query"]["nonportable_extensions"][0]["vendor_name"] = json!("COMMON");
    let parsed = accepted(&document);
    assert_eq!(
        warnings(&document),
        [(
            "WQRY-03",
            "/query/nonportable_extensions/0/vendor_name".to_owned()
        )]
    );
    let current = accepted(&with_extension(&extension_data(&json!({ "limit": 1 }))));
    assert_eq!(parsed.tree, current.tree);
}

#[test]
fn mdl_2_6_wqry_03_comes_after_every_wqry_01() {
    let mut data = extension_data(&json!({}));
    data["namespace"] = json!("semantic_compiler");
    let mut document = with_extension(&data);
    document["contract"] = json!("semantic_compiler.query");
    document["query"]["nonportable_extensions"][0]["vendor_name"] = json!("COMMON");
    let codes: Vec<&str> = warnings(&document)
        .into_iter()
        .map(|(code, _)| code)
        .collect();
    assert_eq!(codes, ["WQRY-01", "WQRY-01", "WQRY-03"]);
}
