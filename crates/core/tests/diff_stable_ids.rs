//! The model diff of documents whose entries carry stable ids (SID-2.3, SID-2.5, SID-3, SID-5,
//! DEP-4), on hand-built model-dependency documents.
//!
//! `cfg(test)` marks the helpers as test code, where `unwrap` is allowed (clippy.toml).

use menura_contracts::types::dependencies::{ChangeKind, ModelDependenciesDocument};
use menura_contracts::{ContractKind, canonical_json, validate_structure};
use menura_core::diff;
use serde_json::{Value, json};

#[cfg(test)]
/// A definition hash made of one repeated hexadecimal digit.
fn hash(digit: char) -> String {
    digit.to_string().repeat(64)
}

#[cfg(test)]
/// An entry of `object` with the definition hash of `digit`, and `id` when given.
fn entry(object: &str, digit: char, id: Option<&str>) -> Value {
    let mut entry = json!({
        "object": object,
        "definition_hash": hash(digit),
        "usable": true,
        "model_inputs": [],
        "physical_inputs": [],
        "security_policies": []
    });
    if object.starts_with("metric:") {
        entry["kind"] = json!("base");
    }
    if let Some(id) = id {
        entry["id"] = json!(id);
    }
    entry
}

#[cfg(test)]
/// A model-dependency document of contract version `version` whose lists hold `entries`, each
/// in the list of the kind of its `object`, in the order given.
fn document_of_version(version: &str, model: char, entries: &[Value]) -> ModelDependenciesDocument {
    let list = |kind: &str| -> Vec<Value> {
        entries
            .iter()
            .filter(|entry| {
                entry["object"]
                    .as_str()
                    .is_some_and(|object| object.starts_with(&format!("{kind}:")))
            })
            .cloned()
            .collect()
    };
    let document = json!({
        "contract": "menura.model_dependencies",
        "contract_version": version,
        "producer": {
            "compiler_version": "0.8.0",
            "ossie_normative": "0.1.1",
            "ossie_tracked_commit": "0123456789abcdef0123456789abcdef01234567",
            "tzdata_version": "2026a"
        },
        "model_hash": hash(model),
        "datasets": list("dataset"),
        "relationships": list("relationship"),
        "fields": list("field"),
        "metrics": list("metric"),
        "policies": list("policy")
    });
    assert_eq!(
        validate_structure(ContractKind::ModelDependencies, &document),
        Ok(())
    );
    serde_json::from_value(document).unwrap()
}

#[cfg(test)]
fn document(model: char, entries: &[Value]) -> ModelDependenciesDocument {
    document_of_version("1.2.0", model, entries)
}

#[cfg(test)]
/// The diff of two documents, checked against the model-diff schema.
fn diff_value(old: &ModelDependenciesDocument, new: &ModelDependenciesDocument) -> Value {
    let document = diff(old, new).unwrap();
    let value = serde_json::to_value(&document).unwrap();
    assert_eq!(validate_structure(ContractKind::ModelDiff, &value), Ok(()));
    assert_eq!(document.old_model_hash, old.model_hash);
    assert_eq!(document.new_model_hash, new.model_hash);
    value
}

#[cfg(test)]
/// The `changes` of the diff of `old` and `new`.
fn changes(old: &[Value], new: &[Value]) -> Value {
    diff_value(&document('1', old), &document('2', new))["changes"].clone()
}

#[cfg(test)]
fn removed(object: &str) -> Value {
    json!({"object": object, "change": "removed"})
}

#[cfg(test)]
fn added(object: &str) -> Value {
    json!({"object": object, "change": "added"})
}

#[cfg(test)]
fn changed(object: &str) -> Value {
    json!({"object": object, "change": "changed"})
}

#[cfg(test)]
/// The two entries of a rename of `old` into `new` (SID-5.3).
fn rename(old: &str, new: &str, definition_changed: bool) -> [Value; 2] {
    [
        json!({"object": old, "change": "removed", "renamed_to": new,
               "definition_changed": definition_changed}),
        json!({"object": new, "change": "added", "renamed_from": old,
               "definition_changed": definition_changed}),
    ]
}

#[test]
fn sid_5_3_a_metric_renamed_under_one_id_keeps_its_definition() {
    assert_eq!(
        changes(
            &[entry("metric:GROSS_REVENUE", 'a', Some("met-7f3c2a"))],
            &[entry("metric:REVENUE", 'a', Some("met-7f3c2a"))],
        ),
        json!(rename("metric:GROSS_REVENUE", "metric:REVENUE", false))
    );
}

#[test]
fn sid_5_3_a_metric_renamed_under_one_id_with_a_changed_definition() {
    assert_eq!(
        changes(
            &[entry("metric:GROSS_REVENUE", 'a', Some("met-7f3c2a"))],
            &[entry("metric:REVENUE", 'b', Some("met-7f3c2a"))],
        ),
        json!(rename("metric:GROSS_REVENUE", "metric:REVENUE", true))
    );
}

#[test]
fn sid_3_1_a_field_moved_to_another_dataset_under_one_id_is_a_rename() {
    assert_eq!(
        changes(
            &[
                entry("dataset:CUSTOMERS", '1', None),
                entry("dataset:ORDERS", '2', None),
                entry("field:ORDERS.REGION", 'a', Some("urn:acme:field:42")),
            ],
            &[
                entry("dataset:CUSTOMERS", '1', None),
                entry("dataset:ORDERS", '2', None),
                entry("field:CUSTOMERS.REGION", 'b', Some("urn:acme:field:42")),
            ],
        ),
        json!([
            rename("field:ORDERS.REGION", "field:CUSTOMERS.REGION", true)[1],
            rename("field:ORDERS.REGION", "field:CUSTOMERS.REGION", true)[0],
        ])
    );
}

#[test]
fn sid_5_3_a_field_moved_under_its_name_with_an_equal_hash_is_a_rename() {
    let [removed_entry, added_entry] =
        rename("field:ORDERS.REGION", "field:CUSTOMERS.REGION", false);
    assert_eq!(
        changes(
            &[
                entry("dataset:CUSTOMERS", '1', None),
                entry("dataset:ORDERS", '2', None),
                entry("field:ORDERS.REGION", 'a', Some("fld-region")),
            ],
            &[
                entry("dataset:CUSTOMERS", '1', None),
                entry("dataset:ORDERS", '2', None),
                entry("field:CUSTOMERS.REGION", 'a', Some("fld-region")),
            ],
        ),
        json!([added_entry, removed_entry])
    );
}

#[test]
fn sid_3_1_a_dataset_metric_that_becomes_a_model_metric_is_a_rename() {
    assert_eq!(
        changes(
            &[entry("metric:ORDERS.TOTAL", 'a', Some("met-total"))],
            &[entry("metric:TOTAL", 'a', Some("met-total"))],
        ),
        json!([
            rename("metric:ORDERS.TOTAL", "metric:TOTAL", false)[0],
            rename("metric:ORDERS.TOTAL", "metric:TOTAL", false)[1],
        ])
    );
}

#[test]
fn sid_5_3_a_policy_renamed_under_one_id() {
    assert_eq!(
        changes(
            &[entry("policy:STORES.NORTH_ONLY", 'a', Some("pol-region"))],
            &[entry("policy:STORES.REGION_SCOPE", 'a', Some("pol-region"))],
        ),
        json!(rename(
            "policy:STORES.NORTH_ONLY",
            "policy:STORES.REGION_SCOPE",
            false
        ))
    );
}

#[test]
fn sid_3_1_a_dataset_and_a_metric_with_equal_ids_are_never_paired() {
    assert_eq!(
        changes(
            &[entry("dataset:ORDERS", 'a', Some("shared-7"))],
            &[entry("metric:ORDERS", 'a', Some("shared-7"))],
        ),
        json!([removed("dataset:ORDERS"), added("metric:ORDERS")])
    );
}

#[test]
fn sid_3_2_sid_5_5_an_object_whose_id_changed_is_removed_then_added() {
    assert_eq!(
        changes(
            &[
                entry("metric:REVENUE", 'a', Some("met-old")),
                entry("metric:TOTAL", 'c', None),
            ],
            &[
                entry("metric:REVENUE", 'a', Some("met-new")),
                entry("metric:TOTAL", 'c', None),
            ],
        ),
        json!([removed("metric:REVENUE"), added("metric:REVENUE")])
    );
}

#[test]
fn sid_3_3_adding_an_id_to_an_element_reports_nothing() {
    assert_eq!(
        changes(
            &[entry("field:ORDERS.REGION", 'a', None)],
            &[entry("field:ORDERS.REGION", 'a', Some("fld-region"))],
        ),
        json!([])
    );
}

#[test]
fn sid_3_3_removing_the_id_of_an_element_reports_nothing() {
    assert_eq!(
        changes(
            &[entry("relationship:ORDERS_CUSTOMERS", 'a', Some("rel-1"))],
            &[entry("relationship:ORDERS_CUSTOMERS", 'a', None)],
        ),
        json!([])
    );
}

#[test]
fn sid_5_1_an_id_carried_twice_in_one_kind_pairs_nothing() {
    assert_eq!(
        changes(
            &[
                entry("metric:A", 'a', Some("met-dup")),
                entry("metric:B", 'b', Some("met-dup")),
            ],
            &[entry("metric:C", 'a', Some("met-dup"))],
        ),
        json!([removed("metric:A"), removed("metric:B"), added("metric:C")])
    );
    assert_eq!(
        changes(
            &[entry("metric:A", 'a', Some("met-dup"))],
            &[
                entry("metric:B", 'a', Some("met-dup")),
                entry("metric:C", 'a', Some("met-dup")),
            ],
        ),
        json!([removed("metric:A"), added("metric:B"), added("metric:C")])
    );
}

#[test]
fn sid_5_2_unpaired_entries_are_paired_by_name_unless_both_carry_an_id() {
    assert_eq!(
        changes(
            &[
                entry("metric:A", 'a', Some("met-a")),
                entry("metric:B", 'b', None),
            ],
            &[
                entry("metric:A", 'c', None),
                entry("metric:B", 'b', Some("met-b")),
            ],
        ),
        json!([changed("metric:A")])
    );
}

#[test]
fn sid_2_3_ids_differing_only_in_case_are_not_paired() {
    assert_eq!(
        changes(
            &[entry("metric:GROSS_REVENUE", 'a', Some("Met-1"))],
            &[entry("metric:REVENUE", 'a', Some("met-1"))],
        ),
        json!([removed("metric:GROSS_REVENUE"), added("metric:REVENUE")])
    );
}

#[test]
fn sid_2_5_an_id_reused_by_another_element_is_reported_as_declared() {
    assert_eq!(
        changes(
            &[entry("metric:CHURN", 'a', Some("met-9"))],
            &[entry("metric:NET_MARGIN", 'b', Some("met-9"))],
        ),
        json!(rename("metric:CHURN", "metric:NET_MARGIN", true))
    );
}

#[test]
fn sid_5_5_a_renamed_old_object_taken_by_an_element_without_id() {
    let [renamed_away, renamed_into] = rename("metric:A", "metric:B", false);
    assert_eq!(
        changes(
            &[entry("metric:A", 'a', Some("met-1"))],
            &[
                entry("metric:A", 'c', None),
                entry("metric:B", 'a', Some("met-1")),
            ],
        ),
        json!([renamed_away, added("metric:A"), renamed_into])
    );
}

#[test]
fn sid_5_4_ignoring_the_rename_members_reads_a_removal_and_an_addition() {
    let with_ids = changes(
        &[entry("metric:GROSS_REVENUE", 'a', Some("met-1"))],
        &[entry("metric:REVENUE", 'a', Some("met-1"))],
    );
    let without_ids = changes(
        &[entry("metric:GROSS_REVENUE", 'a', None)],
        &[entry("metric:REVENUE", 'a', None)],
    );
    let read_as_1_0_0: Vec<Value> = with_ids
        .as_array()
        .unwrap()
        .iter()
        .map(|change| json!({"object": change["object"], "change": change["change"]}))
        .collect();
    assert_eq!(json!(read_as_1_0_0), without_ids);
}

#[cfg(test)]
/// Old and new entries of every kind without ids: one unchanged, one changed, one removed and
/// one added element.
fn entries_without_ids() -> (Vec<Value>, Vec<Value>) {
    let old = vec![
        entry("dataset:ORDERS", '1', None),
        entry("relationship:ORDERS_CUSTOMERS", '2', None),
        entry("field:ORDERS.AMOUNT", '3', None),
        entry("metric:GROSS", '4', None),
        entry("metric:TOTAL", '5', None),
        entry("policy:ORDERS.NORTH_ONLY", '6', None),
    ];
    let new = vec![
        entry("dataset:ORDERS", '1', None),
        entry("relationship:ORDERS_CLIENTS", '2', None),
        entry("field:ORDERS.AMOUNT", '9', None),
        entry("metric:NET", '4', None),
        entry("metric:TOTAL", '5', None),
        entry("policy:ORDERS.NORTH_ONLY", '7', None),
    ];
    (old, new)
}

#[cfg(test)]
fn changes_without_ids() -> Value {
    json!([
        added("relationship:ORDERS_CLIENTS"),
        removed("relationship:ORDERS_CUSTOMERS"),
        changed("field:ORDERS.AMOUNT"),
        removed("metric:GROSS"),
        added("metric:NET"),
        changed("policy:ORDERS.NORTH_ONLY"),
    ])
}

#[test]
fn sid_5_6_documents_without_ids_give_the_diff_of_version_1_0_0() {
    let (old, new) = entries_without_ids();
    assert_eq!(changes(&old, &new), changes_without_ids());
}

#[test]
fn sid_5_6_documents_of_versions_1_0_0_and_1_1_0_are_decoded_and_diffed() {
    let (old, new) = entries_without_ids();
    for version in ["1.0.0", "1.1.0"] {
        let old_document = document_of_version(version, '1', &old);
        let new_document = document_of_version(version, '2', &new);
        assert_eq!(
            diff_value(&old_document, &new_document)["changes"],
            changes_without_ids()
        );
    }
}

#[test]
fn sid_5_7_the_same_documents_give_the_same_canonical_json() {
    let old = document(
        '1',
        &[
            entry("metric:A", 'a', Some("met-1")),
            entry("metric:C", 'c', Some("met-dup")),
            entry("metric:D", 'd', Some("met-dup")),
        ],
    );
    let new = document(
        '2',
        &[
            entry("metric:A", 'e', None),
            entry("metric:B", 'a', Some("met-1")),
            entry("metric:C", 'c', Some("met-dup")),
        ],
    );
    let first = canonical_json(&diff_value(&old, &new));
    let second = canonical_json(&diff_value(&old.clone(), &new.clone()));
    assert_eq!(first, second);
}

#[test]
fn sid_5_7_equal_hashes_and_different_objects_without_ids_are_removed_and_added() {
    assert_eq!(
        changes(
            &[entry("metric:GROSS_REVENUE", 'a', None)],
            &[entry("metric:REVENUE", 'a', None)],
        ),
        json!([removed("metric:GROSS_REVENUE"), added("metric:REVENUE")])
    );
}

#[test]
fn dep_4_1_diff_reads_only_hashes_objects_and_ids() {
    let old = document('1', &[entry("dataset:ORDERS", 'a', Some("ds-1"))]);
    let mut other = entry("dataset:ORDERS", 'a', Some("ds-1"));
    other["usable"] = json!(false);
    other["query_error_code"] = json!("E0C-40");
    other["model_inputs"] = json!(["field:ORDERS.AMOUNT"]);
    let new = document('2', &[other]);
    assert_eq!(diff_value(&old, &new)["changes"], json!([]));
}

#[test]
fn dep_4_2_a_rename_under_one_id_is_still_a_removal_and_an_addition() {
    let old = document('1', &[entry("dataset:ORDERS", 'a', Some("ds-1"))]);
    let new = document('2', &[entry("dataset:SALES", 'a', Some("ds-1"))]);
    let kinds: Vec<(String, ChangeKind)> = diff(&old, &new)
        .unwrap()
        .changes
        .into_iter()
        .map(|change| (change.object, change.change))
        .collect();
    assert_eq!(
        kinds,
        [
            ("dataset:ORDERS".to_owned(), ChangeKind::Removed),
            ("dataset:SALES".to_owned(), ChangeKind::Added),
        ]
    );
}

#[test]
fn dep_4_3_rename_entries_are_each_placed_by_their_own_object() {
    assert_eq!(
        changes(
            &[
                entry("dataset:ORDERS", '1', None),
                entry("metric:A", 'a', None),
                entry("metric:M", 'b', Some("met-1")),
            ],
            &[
                entry("dataset:ORDERS", '2', None),
                entry("metric:A", 'a', None),
                entry("metric:Z", 'b', Some("met-1")),
                entry("metric:B", 'c', None),
            ],
        ),
        json!([
            changed("dataset:ORDERS"),
            added("metric:B"),
            rename("metric:M", "metric:Z", false)[0],
            rename("metric:M", "metric:Z", false)[1],
        ])
    );
}
