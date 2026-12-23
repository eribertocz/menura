//! The vendor token of the compiler's entries (MDL-2.6): `MENURA` in the development line, with
//! `COMMON` read as ours until 2.0.0 (`W0C-03`), and `COMMON` alone in 0.1.1.

use menura_contracts::types::audit_record::OssieFormat;

use super::output::{Extensions, ExtensionsFailure};
use super::{DEFAULT_NAMESPACE, validate_extensions};
use crate::read::read_document;
use crate::structure::validate_structure;

const OURS: &str = "{namespace: menura, version: 1, access: {mode: authenticated}}";

/// A development-line model whose orders dataset carries the entries `entries`, each a
/// `(vendor_name, data)` pair.
fn development(entries: &[(&str, &str)]) -> String {
    let header = "version: 0.3.0.dev0\nname: shop\ndatasets:\n  - name: orders\n    source: shop.orders\n    nonportable_extensions:\n";
    let lines: String = entries
        .iter()
        .map(|(vendor, data)| {
            [
                "      - vendor_name: ",
                vendor,
                "\n        data: ",
                data,
                "\n",
            ]
            .concat()
        })
        .collect();
    format!("{header}{lines}")
}

fn validate(text: &str, format: OssieFormat) -> Result<Extensions, ExtensionsFailure> {
    let document = read_document(text.as_bytes()).expect("the document is read");
    let structure = validate_structure(&document, format, None).expect("the structure is valid");
    validate_extensions(&document, &structure.semantic_model, DEFAULT_NAMESPACE)
}

fn summary(found: &[super::diagnostic::ExtensionDiagnostic]) -> Vec<(&'static str, String)> {
    found
        .iter()
        .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.pointer.to_string()))
        .collect()
}

#[test]
fn mdl_2_6_vendor_menura_001_an_entry_of_ours_is_read_without_warning() {
    let extensions =
        validate(&development(&[("MENURA", OURS)]), OssieFormat::Development).expect("accepted");
    assert_eq!(extensions.entries.len(), 1);
    assert!(extensions.warnings.is_empty());
}

#[test]
fn mdl_2_6_vendor_common_deprecated_002_is_read_as_ours_with_w0c_03_at_its_vendor_name() {
    let extensions =
        validate(&development(&[("COMMON", OURS)]), OssieFormat::Development).expect("accepted");
    assert_eq!(extensions.entries.len(), 1);
    assert_eq!(
        summary(&extensions.warnings),
        [(
            "W0C-03",
            "/datasets/0/nonportable_extensions/0/vendor_name".to_owned()
        )]
    );
}

#[test]
fn mdl_2_6_vendor_both_003_a_menura_and_a_common_entry_are_two_entries_of_ours() {
    let failure = validate(
        &development(&[("MENURA", OURS), ("COMMON", OURS)]),
        OssieFormat::Development,
    )
    .expect_err("rejected");
    assert_eq!(
        summary(&failure.errors),
        [("E0C-04", "/datasets/0/nonportable_extensions/1".to_owned())]
    );
}

#[test]
fn mdl_2_6_vendor_other_namespace_004_is_kept_uninterpreted() {
    let other = "{namespace: other_tool, version: 7, anything: [1, 2]}";
    let extensions = validate(
        &development(&[("MENURA", OURS), ("MENURA", other)]),
        OssieFormat::Development,
    )
    .expect("accepted");
    assert_eq!(extensions.entries.len(), 1);
    assert!(extensions.warnings.is_empty());
}

#[test]
fn mdl_2_6_0_1_1_common_007_a_release_entry_is_read_without_warning() {
    let release = "version: \"0.1.1\"\nsemantic_model:\n  - name: shop\n    datasets:\n      - name: orders\n        source: shop.orders\n        custom_extensions:\n          - vendor_name: COMMON\n            data: '{\"namespace\": \"menura\", \"version\": 1, \"access\": {\"mode\": \"authenticated\"}}'\n";
    let extensions = validate(release, OssieFormat::Release).expect("accepted");
    assert_eq!(extensions.entries.len(), 1);
    assert!(extensions.warnings.is_empty());
}
