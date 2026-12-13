//! Contract document tests: CON-0.1, CON-0.2, CON-1, PLN-5, DSC-2, DSC-3.1, DEP-3.5, SID-4.1 and
//! SID-5.3. The schema verdicts of each contract are the cases of `spec/contracts/corpus/`
//! (`tests/corpus.rs`).

// `cfg(test)` marks the helpers as test code, where `expect` is allowed (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::ContractDocument;
use menura_contracts::types::audit_record::AuditRecordDocument;
use menura_contracts::types::catalog::{CatalogSchemaDocument, CatalogStateDocument};
use menura_contracts::types::compiled_plan::{CompileErrorDocument, CompiledPlanDocument};
use menura_contracts::types::dependencies::{
    ChangeKind, ModelDependenciesDocument, ModelDiffDocument, Rename,
};
use menura_contracts::types::descriptions::{IntegrityChecksDocument, ModelDescriptionDocument};
use menura_contracts::types::migration_report::MigrationReportDocument;
use menura_contracts::types::query::QueryDocument;
use menura_contracts::types::security_context::SecurityContextDocument;
use menura_contracts::{
    ContractKind, ContractVersion, FORMER_NAMESPACE, NAMESPACE, validate_structure,
};
use serde_json::{Value, json};
use support::{adding, assert_invalid_at, assert_valid, example, examples, with, without};

/// Decodes into the Rust type and encodes back; `None` when either step fails.
fn round_trip<T: ContractDocument>(document: &Value) -> Option<Value> {
    let decoded: T = serde_json::from_value(document.clone()).ok()?;
    serde_json::to_value(decoded).ok()
}

fn round_trip_of(kind: ContractKind, document: &Value) -> Option<Value> {
    match kind {
        ContractKind::CatalogSchema => round_trip::<CatalogSchemaDocument>(document),
        ContractKind::CatalogState => round_trip::<CatalogStateDocument>(document),
        ContractKind::Query => round_trip::<QueryDocument>(document),
        ContractKind::SecurityContext => round_trip::<SecurityContextDocument>(document),
        ContractKind::CompiledPlan => round_trip::<CompiledPlanDocument>(document),
        ContractKind::CompileError => round_trip::<CompileErrorDocument>(document),
        ContractKind::AuditRecord => round_trip::<AuditRecordDocument>(document),
        ContractKind::ModelDescription => round_trip::<ModelDescriptionDocument>(document),
        ContractKind::IntegrityChecks => round_trip::<IntegrityChecksDocument>(document),
        ContractKind::ModelDependencies => round_trip::<ModelDependenciesDocument>(document),
        ContractKind::ModelDiff => round_trip::<ModelDiffDocument>(document),
        ContractKind::MigrationReport => round_trip::<MigrationReportDocument>(document),
    }
}

/// The tables of a contracts README: the main table (the first one) and the tables under a
/// heading that starts with "Planned for".
struct ContractTables<'a> {
    main: Vec<&'a str>,
    planned: Vec<&'a str>,
}

/// Reads the local name of every contract in the main and planned tables of `readme`.
///
/// Each table names a contract with its name or its former name (CON-0.5), in whichever column
/// holds the `contract` value, so every code span of every table row is read and only the part
/// after the namespace is kept.
fn contract_tables(readme: &str) -> ContractTables<'_> {
    let mut tables = ContractTables {
        main: Vec::new(),
        planned: Vec::new(),
    };
    let mut table_count = 0;
    let mut in_table = false;
    let mut under_planned_heading = false;
    for line in readme.lines() {
        if let Some(heading) = line.strip_prefix('#') {
            under_planned_heading = heading
                .trim_start_matches('#')
                .trim()
                .starts_with("Planned for");
        }
        let is_row = line.starts_with('|');
        if is_row && !in_table {
            table_count += 1;
        }
        in_table = is_row;
        if !is_row {
            continue;
        }
        let target = if table_count == 1 {
            &mut tables.main
        } else if under_planned_heading {
            &mut tables.planned
        } else {
            continue;
        };
        target.extend(
            line.split('`')
                .skip(1)
                .step_by(2)
                .filter_map(|name| name.split_once('.'))
                .filter(|(namespace, _)| [NAMESPACE, FORMER_NAMESPACE].contains(namespace))
                .map(|(_, local_name)| local_name),
        );
    }
    tables
}

fn kind_names() -> Vec<&'static str> {
    ContractKind::ALL
        .iter()
        .map(|kind| kind.local_name())
        .collect()
}

/// The contracts of the main table that have no `ContractKind`.
fn contracts_without_kind<'a>(readme: &'a str, kinds: &[&str]) -> Vec<&'a str> {
    contract_tables(readme)
        .main
        .into_iter()
        .filter(|name| !kinds.contains(name))
        .collect()
}

/// The kinds listed neither in the main table nor in a planned table.
fn kinds_listed_nowhere<'a>(readme: &str, kinds: &[&'a str]) -> Vec<&'a str> {
    let tables = contract_tables(readme);
    kinds
        .iter()
        .copied()
        .filter(|kind| !tables.main.contains(kind) && !tables.planned.contains(kind))
        .collect()
}

const CONTRACTS_README: &str = include_str!("../../../spec/contracts/README.md");

/// A README with a produced contract, a planned contract that has a kind and a planned
/// contract that has none yet.
const SAMPLE_README: &str = "\
| Contract | `contract` value |
|---|---|
| Query | `menura.query` |

## Planned for 0.9.0

| Contract | `contract` value |
|---|---|
| Model diff | `menura.model_diff` |
| Future thing | `menura.future_thing` |
";

#[test]
fn con_0_1_every_public_contract_has_a_kind() {
    assert_eq!(
        contracts_without_kind(CONTRACTS_README, &kind_names()),
        Vec::<&str>::new()
    );
    assert_eq!(
        contracts_without_kind(SAMPLE_README, &["query", "model_diff"]),
        Vec::<&str>::new(),
        "a planned contract may have no kind yet"
    );
    assert_eq!(
        contracts_without_kind(SAMPLE_README, &["model_diff"]),
        vec!["query"],
        "a main-table contract without a kind is reported"
    );
}

#[test]
fn con_0_1_every_kind_is_listed_as_produced_or_planned() {
    assert_eq!(
        kinds_listed_nowhere(CONTRACTS_README, &kind_names()),
        Vec::<&str>::new()
    );
    assert_eq!(
        kinds_listed_nowhere(SAMPLE_README, &["query", "model_diff"]),
        Vec::<&str>::new(),
        "a kind may be listed in the main table or in a planned table"
    );
    assert_eq!(
        kinds_listed_nowhere(SAMPLE_README, &["query", "catalog_state"]),
        vec!["catalog_state"],
        "a kind listed nowhere is reported"
    );
}

#[test]
fn con_0_2_every_contract_has_a_valid_example_and_a_versioned_schema_id() {
    for kind in ContractKind::ALL {
        assert!(
            examples().iter().any(|example| example.kind == kind),
            "{kind} has an example"
        );
    }
    for example in examples() {
        let document: Value = serde_json::from_str(example.text).expect("example is JSON");
        assert_valid(example.kind, &document);
        // An example may still carry a previous minor version (CON-0.5); it must be accepted.
        let version = document["contract_version"]
            .as_str()
            .and_then(ContractVersion::parse)
            .expect("the example has a contract version");
        assert!(
            example.kind.accepts_version(version),
            "{}: version {version} is accepted",
            example.file
        );
    }
}

#[test]
fn con_0_2_every_example_round_trips_unchanged() {
    for example in examples() {
        let document: Value = serde_json::from_str(example.text).expect("example is JSON");
        assert_eq!(
            round_trip_of(example.kind, &document),
            Some(document.clone()),
            "{}",
            example.file
        );
    }
}

#[test]
fn con_1_every_object_is_closed() {
    for example in examples() {
        let document: Value = serde_json::from_str(example.text).expect("example is JSON");
        let open = adding(document, "", "unknown_member", json!(1));
        assert_invalid_at(example.kind, &open, "/unknown_member");
    }
    let column = adding(
        example("catalog-schema.example.json"),
        "/relations/0/columns/0",
        "extra",
        json!(true),
    );
    assert_invalid_at(
        ContractKind::CatalogSchema,
        &column,
        "/relations/0/columns/0/extra",
    );
    let logical_type = adding(
        example("catalog-schema.example.json"),
        "/relations/0/columns/1/logical_type",
        "bits",
        json!(8),
    );
    assert_invalid_at(
        ContractKind::CatalogSchema,
        &logical_type,
        "/relations/0/columns/1/logical_type",
    );
}

#[test]
fn con_1_typed_documents_reject_unknown_members() {
    let open = adding(
        example("security-context.example.json"),
        "",
        "extra",
        json!(1),
    );
    assert!(serde_json::from_value::<SecurityContextDocument>(open).is_err());
    let nested = adding(
        example("query.json-form.example.json"),
        "/query",
        "extra",
        json!(1),
    );
    assert!(serde_json::from_value::<QueryDocument>(nested).is_err());
}

#[test]
fn pln_5_a_null_location_round_trips() {
    let null_location = with(
        example("compile-error.example.json"),
        "/errors/0/location",
        Value::Null,
    );
    assert_eq!(
        round_trip::<CompileErrorDocument>(&null_location),
        Some(null_location)
    );
}

#[test]
fn dsc_2_a_null_ai_context_round_trips() {
    let context = adding(
        example("model-description.example.json"),
        "/metrics/0",
        "ai_context",
        Value::Null,
    );
    assert_eq!(
        round_trip::<ModelDescriptionDocument>(&context),
        Some(context)
    );
}

#[test]
fn pln_1_a_typed_plan_requires_every_member() {
    let incomplete = without(example("compiled-plan.example.json"), "/lineage");
    assert!(serde_json::from_value::<CompiledPlanDocument>(incomplete).is_err());
}

#[test]
fn dsc_3_1_sql_metrics_round_trips_and_is_absent_before_1_3_0() {
    let document = adding(
        example("model-description.example.json"),
        "/datasets/0",
        "sql_metrics",
        json!(["TOTAL_AMOUNT"]),
    );
    assert_valid(ContractKind::ModelDescription, &document);
    assert_eq!(
        round_trip::<ModelDescriptionDocument>(&document),
        Some(document.clone())
    );
    let decoded: ModelDescriptionDocument = serde_json::from_value(document).unwrap();
    assert_eq!(
        decoded.datasets[0].sql_metrics,
        Some(vec!["TOTAL_AMOUNT".to_owned()])
    );
    let former = with(
        example("model-description.example.json"),
        "/contract_version",
        json!("1.2.0"),
    );
    assert_valid(ContractKind::ModelDescription, &former);
    let decoded: ModelDescriptionDocument = serde_json::from_value(former.clone()).unwrap();
    assert!(
        decoded
            .datasets
            .iter()
            .all(|dataset| dataset.sql_metrics.is_none())
    );
    assert_eq!(
        round_trip::<ModelDescriptionDocument>(&former),
        Some(former)
    );
}

#[test]
fn dep_3_5_sources_round_trips_and_is_absent_in_1_0_0() {
    let document = adding(
        example("model-dependencies.example.json"),
        "/datasets/0",
        "sources",
        json!(["shop.customers"]),
    );
    assert_valid(ContractKind::ModelDependencies, &document);
    assert_eq!(
        round_trip::<ModelDependenciesDocument>(&document),
        Some(document.clone())
    );
    let decoded: ModelDependenciesDocument = serde_json::from_value(document).unwrap();
    assert_eq!(
        decoded.datasets[0].sources,
        Some(vec!["shop.customers".to_owned()])
    );
    let former = with(
        example("model-dependencies.example.json"),
        "/contract_version",
        json!("1.0.0"),
    );
    assert_valid(ContractKind::ModelDependencies, &former);
    let decoded: ModelDependenciesDocument = serde_json::from_value(former.clone()).unwrap();
    assert!(decoded.datasets.iter().all(|entry| entry.sources.is_none()));
    assert_eq!(
        round_trip::<ModelDependenciesDocument>(&former),
        Some(former)
    );
}

#[test]
fn sid_4_1_an_entry_id_round_trips_and_is_absent_before_1_2_0() {
    let document = adding(
        adding(
            example("model-dependencies.example.json"),
            "/datasets/0",
            "id",
            json!("ds-customers"),
        ),
        "/metrics/0",
        "id",
        json!("met-billed"),
    );
    assert_valid(ContractKind::ModelDependencies, &document);
    assert_eq!(
        round_trip::<ModelDependenciesDocument>(&document),
        Some(document.clone())
    );
    let decoded: ModelDependenciesDocument = serde_json::from_value(document).unwrap();
    assert_eq!(decoded.datasets[0].id.as_deref(), Some("ds-customers"));
    assert_eq!(decoded.metrics[0].id.as_deref(), Some("met-billed"));
    for version in ["1.0.0", "1.1.0"] {
        let former = with(
            example("model-dependencies.example.json"),
            "/contract_version",
            json!(version),
        );
        let decoded: ModelDependenciesDocument = serde_json::from_value(former.clone()).unwrap();
        assert!(decoded.datasets.iter().all(|entry| entry.id.is_none()));
        assert!(decoded.metrics.iter().all(|entry| entry.id.is_none()));
        assert_eq!(
            round_trip::<ModelDependenciesDocument>(&former),
            Some(former)
        );
    }
}

/// The model-diff example whose first change is `change`.
fn diff_with_change(change: Value) -> Value {
    with(example("model-diff.example.json"), "/changes/0", change)
}

#[test]
fn sid_5_3_a_typed_change_holds_only_the_rename_shapes_of_the_schema() {
    let removed = diff_with_change(json!({"object": "metric:A", "change": "removed",
        "renamed_to": "metric:B", "definition_changed": true}));
    let added = diff_with_change(json!({"object": "metric:B", "change": "added",
        "renamed_from": "metric:A", "definition_changed": false}));
    for document in [removed, added] {
        assert_valid(ContractKind::ModelDiff, &document);
        assert_eq!(
            round_trip::<ModelDiffDocument>(&document),
            Some(document.clone())
        );
    }
    let forbidden = [
        json!({"object": "metric:A", "change": "changed",
            "renamed_to": "metric:B", "definition_changed": true}),
        json!({"object": "metric:A", "change": "added",
            "renamed_to": "metric:B", "definition_changed": true}),
        json!({"object": "metric:A", "change": "removed",
            "renamed_from": "metric:B", "definition_changed": true}),
        json!({"object": "metric:A", "change": "removed", "renamed_to": "metric:B"}),
        json!({"object": "metric:A", "change": "removed", "definition_changed": true}),
        json!({"object": "metric:A", "change": "removed", "renamed_to": "metric:B",
            "renamed_from": "metric:C", "definition_changed": true}),
    ];
    for change in forbidden {
        let document = diff_with_change(change);
        assert!(validate_structure(ContractKind::ModelDiff, &document).is_err());
        assert_eq!(round_trip::<ModelDiffDocument>(&document), None);
    }
}

#[test]
fn sid_5_3_a_changed_entry_with_a_rename_is_not_encoded() {
    let mut document: ModelDiffDocument =
        serde_json::from_value(example("model-diff.example.json")).unwrap();
    document.changes[0].change = ChangeKind::Changed;
    document.changes[0].rename = Some(Rename {
        counterpart: "metric:B".to_owned(),
        definition_changed: true,
    });
    assert!(serde_json::to_value(&document).is_err());
}
