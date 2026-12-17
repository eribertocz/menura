//! `W0C-42` (SCY-5.1.8): datasets over the same `source` protected differently, with the
//! load option `grant_authenticated_to_all` (DEV-4) and summaries, which are never compared.

use menura_contracts::types::audit_record::{LoadOptions, OssieFormat};

use crate::load_model;

const MIRROR: &str =
    include_str!("../../../../../conformance/models/scy-shared-source-mirror/model.yaml");
const SALES_CATALOG: &str =
    include_str!("../../../../../conformance/models/scy-shared-source-mirror/catalog-schema.json");
const SUMMARIES: &str = include_str!("../../../../../conformance/models/e0-summaries/model.yaml");
const SUMMARIES_CATALOG: &str =
    include_str!("../../../../../conformance/models/e0-summaries/catalog-schema.json");

/// The extension data of `sales_mirror` in `MIRROR`.
const MIRROR_ACCESS: &str = r#""access": {"mode": "roles", "roles": ["analyst"]}"#;

/// Two datasets over `shop.sales`: `sales` without `access`, and `sales_open` with the
/// extension members `access`, or none.
fn without_and_with_access(access: Option<&str>) -> String {
    let dataset = |name: &str| {
        format!(
            "      - name: {name}\n        source: shop.sales\n        primary_key: [sale_id]\n        fields:\n          - name: sale_id\n            expression: {{dialects: [{{dialect: ANSI_SQL, expression: sale_id}}]}}\n"
        )
    };
    let extension = access.map_or(String::new(), |access| {
        format!(
            "        custom_extensions:\n          - vendor_name: COMMON\n            data: '{{\"namespace\": \"menura\", \"version\": 1, {access}}}'\n"
        )
    });
    format!(
        "version: \"0.1.1\"\nsemantic_model:\n  - name: shared\n    custom_extensions:\n      - vendor_name: COMMON\n        data: '{{\"namespace\": \"menura\", \"version\": 1, \"security_context\": {{\"roles\": [\"analyst\"], \"attributes\": []}}}}'\n    datasets:\n{}{}{extension}",
        dataset("sales"),
        dataset("sales_open"),
    )
}

fn options(grant_authenticated_to_all: bool) -> LoadOptions {
    LoadOptions {
        grant_authenticated_to_all,
        ossie_format: OssieFormat::Release,
        namespace: "menura".to_owned(),
        model_name: None,
        data_source: None,
    }
}

/// The codes and pointers of the load warnings of `model` over `catalog`.
fn warnings(model: &str, catalog: &str, grant_authenticated_to_all: bool) -> Vec<(String, String)> {
    let options = options(grant_authenticated_to_all);
    let loaded =
        load_model(model.as_bytes(), catalog.as_bytes(), &options).expect("the model loads");
    loaded
        .warnings
        .into_iter()
        .map(|warning| {
            let pointer = warning
                .location
                .map(|location| location.pointer)
                .unwrap_or_default();
            (warning.code, pointer)
        })
        .collect()
}

fn shared_source(dataset: usize) -> (String, String) {
    (
        "W0C-42".to_owned(),
        format!("/semantic_model/0/datasets/{dataset}/source"),
    )
}

#[test]
fn scy_5_1_8_w0c_42_names_the_first_dataset_at_the_later_source() {
    let loaded = load_model(MIRROR.as_bytes(), SALES_CATALOG.as_bytes(), &options(false))
        .expect("the model loads");
    assert_eq!(loaded.warnings.len(), 1);
    assert_eq!(loaded.warnings[0].code, "W0C-42");
    assert!(loaded.warnings[0].message.contains("`sales_mirror`"));
    assert!(loaded.warnings[0].message.contains("as `sales`"));
}

#[test]
fn scy_5_1_8_w0c_42_a_restricted_mirror_is_not_reported() {
    let restricted = MIRROR.replacen(
        MIRROR_ACCESS,
        r#""access": {"mode": "roles", "roles": ["admin", "analyst"], "fields": [{"names": ["cost"], "roles": ["admin"]}]}, "row_access": [{"name": "mirror_north", "condition": "region = ''NORTH''", "roles": ["analyst"]}, {"name": "mirror_all", "condition": "TRUE", "roles": ["admin"]}]"#,
        1,
    );
    assert_ne!(restricted, MIRROR);
    assert_eq!(warnings(&restricted, SALES_CATALOG, false), []);
}

#[test]
fn scy_5_1_8_dev_4_a_dataset_without_access_counts_as_its_own_mode() {
    let model = without_and_with_access(Some(r#""access": {"mode": "authenticated"}"#));
    let w0c_41 = (
        "W0C-41".to_owned(),
        "/semantic_model/0/datasets/0".to_owned(),
    );
    assert_eq!(
        warnings(&model, SALES_CATALOG, false),
        [w0c_41, shared_source(1)]
    );
    assert_eq!(warnings(&model, SALES_CATALOG, true), []);
}

#[test]
fn scy_5_1_8_dev_4_two_datasets_without_access_are_protected_alike() {
    let model = without_and_with_access(None);
    let w0c_41 = |dataset: usize| {
        (
            "W0C-41".to_owned(),
            format!("/semantic_model/0/datasets/{dataset}"),
        )
    };
    assert_eq!(
        warnings(&model, SALES_CATALOG, false),
        [w0c_41(0), w0c_41(1)]
    );
}

#[test]
fn scy_5_1_8_summaries_are_never_compared() {
    let view = "      - name: daily_view\n        source: shop.orders_daily\n        primary_key: [order_date, region]\n        fields:\n          - name: order_date\n            expression: {dialects: [{dialect: ANSI_SQL, expression: order_date}]}\n          - name: region\n            expression: {dialects: [{dialect: ANSI_SQL, expression: region}]}\n        custom_extensions:\n          - vendor_name: COMMON\n            data: '{\"namespace\": \"menura\", \"version\": 1, \"access\": {\"mode\": \"authenticated\"}}'\n";
    let before = SUMMARIES.replacen(
        "      - name: orders_daily\n",
        &format!("{view}      - name: orders_daily\n"),
        1,
    );
    let after = SUMMARIES.replacen("    metrics:\n", &format!("{view}    metrics:\n"), 1);
    for model in [before, after] {
        assert_ne!(model, SUMMARIES);
        let found = warnings(&model, SUMMARIES_CATALOG, false);
        assert!(found.iter().all(|(code, _)| code != "W0C-42"), "{found:?}");
    }
}
