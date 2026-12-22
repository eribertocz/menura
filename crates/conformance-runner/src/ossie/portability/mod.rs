//! The portability ladder of Apache Ossie, `compliance/portability` at the tracked commit
//! (OSS-2.7): every element under test of every variant goes through `migrate` and `describe`,
//! and its outcome (OSS-2.7a) is compared with `portability-outcomes.yaml` (OSS-2.7b).

pub mod grading;
pub mod manifest;
pub mod outcomes;

use std::path::Path;

use menura_core::{
    DescribeResult, InputDocument, LoadOptions, OssieFormat, describe, load, migrate, validate,
};
use serde_json::Value;

use crate::case::{CaseId, RuleId};
use crate::error::{RunnerError, RunnerErrorKind};
use crate::fixture::{read_bytes, read_text};
use crate::report::{CaseResult, CaseStatus};
use grading::{Described, Migrated, describe_outcome, element_pointer, migrate_outcome};
use manifest::{Element, Variant, parse_manifest};
use outcomes::{ExpectedOutcomes, PortabilityOutcomes, check_outcomes, parse_outcomes};

/// The folder of the ladder, under `conformance/ossie/`.
const PORTABILITY_FOLDER: &str = "portability";

/// The list of expected outcomes, under `conformance/ossie/`.
const OUTCOMES_FILE: &str = "portability-outcomes.yaml";

/// The suffix of a fixture file; its catalog schema replaces it with `.catalog-schema.json`.
const FIXTURE_SUFFIX: &str = ".ossie.yaml";

/// The manifest's variants and their expected outcomes, checked against each other.
pub struct Ladder {
    variants: Vec<Variant>,
    outcomes: PortabilityOutcomes,
}

/// Reads the manifest and the expected outcomes of `ossie_directory` and checks them against
/// each other (OSS-2.7b), without running anything.
///
/// # Errors
///
/// Returns a [`RunnerError`] when a file cannot be read or parsed, or the list is out of step
/// with the manifest ([`RunnerErrorKind::PortabilityOutcomes`]).
pub fn read_ladder(ossie_directory: &Path) -> Result<Ladder, RunnerError> {
    let manifest_path = ossie_directory
        .join(PORTABILITY_FOLDER)
        .join("manifest.yaml");
    let variants = parse_manifest(&read_text(&manifest_path)?)
        .map_err(|kind| RunnerError::new(kind, &manifest_path))?;
    let outcomes_path = ossie_directory.join(OUTCOMES_FILE);
    let outcomes = parse_outcomes(&read_text(&outcomes_path)?)
        .map_err(|kind| RunnerError::new(kind, &outcomes_path))?;
    check_outcomes(&outcomes, &variants).map_err(|kind| RunnerError::new(kind, &outcomes_path))?;
    Ok(Ladder { variants, outcomes })
}

/// Runs every element of every variant of the ladder through `migrate` and `describe`, with
/// the load options and the security context of OSS-2.7, and gives one result per element and
/// function, passed when its outcome is the expected one.
///
/// # Errors
///
/// Returns a [`RunnerError`] when a fixture or its catalog schema cannot be read.
pub fn run_ladder(
    ladder: &Ladder,
    ossie_directory: &Path,
    security_context: &Value,
) -> Result<Vec<CaseResult>, RunnerError> {
    let folder = ossie_directory.join(PORTABILITY_FOLDER);
    let mut results = Vec::new();
    for variant in &ladder.variants {
        let run = VariantRun::new(&folder, variant, security_context)?;
        for element in &variant.elements {
            let expected = ladder
                .outcomes
                .get(&variant.id)
                .and_then(|elements| elements.get(&element.name));
            results.extend(run.results(variant, element, expected));
        }
    }
    Ok(results)
}

/// What the functions return for one fixture.
struct VariantRun {
    fixture: Value,
    migrated: Migrated,
    described: Described,
}

impl VariantRun {
    fn new(
        folder: &Path,
        variant: &Variant,
        security_context: &Value,
    ) -> Result<Self, RunnerError> {
        let fixture_path = folder.join(&variant.file);
        let model = read_bytes(&fixture_path)?;
        let catalog_name = variant.file.trim_end_matches(FIXTURE_SUFFIX);
        let catalog = read_bytes(&folder.join(format!("{catalog_name}.catalog-schema.json")))?;
        let fixture: Value = serde_saphyr::from_slice(&model).map_err(|error| {
            RunnerError::new(RunnerErrorKind::Malformed(error.to_string()), &fixture_path)
        })?;
        let options = load_options();
        Ok(Self {
            fixture,
            migrated: migrated(&model, &options),
            described: described(&model, &catalog, &options, security_context),
        })
    }

    /// The two results of `element`, through `migrate` then `describe`.
    fn results(
        &self,
        variant: &Variant,
        element: &Element,
        expected: Option<&ExpectedOutcomes>,
    ) -> [CaseResult; 2] {
        let pointer = element_pointer(&self.fixture, element);
        let actual = |function: &str| match (&pointer, function) {
            (None, _) => Err("the fixture has no such element".to_owned()),
            (Some(pointer), "migrate") => migrate_outcome(&self.migrated, &self.fixture, pointer),
            (Some(pointer), _) => Ok(describe_outcome(&self.described, element, pointer)),
        };
        ["migrate", "describe"].map(|function| CaseResult {
            id: CaseId::new(format!(
                "{PORTABILITY_FOLDER}/{}#{}/{function}",
                variant.id, element.name
            )),
            rules: rules(function),
            status: status(
                actual(function),
                expected.map(|entry| match function {
                    "migrate" => entry.migrate,
                    _ => entry.describe,
                }),
            ),
        })
    }
}

/// The rules a result covers.
fn rules(function: &str) -> Vec<RuleId> {
    let own = if function == "migrate" {
        "MIG-3.3"
    } else {
        "DSC-3.7"
    };
    ["OSS-2.7", "OSS-2.7a", "OSS-2.7b", own]
        .into_iter()
        .map(RuleId::new)
        .collect()
}

/// The status of an element whose outcome is `actual` and whose listed outcome is `expected`.
fn status(
    actual: Result<outcomes::Outcome, String>,
    expected: Option<outcomes::Outcome>,
) -> CaseStatus {
    match (actual, expected) {
        (Err(reason), _) => CaseStatus::Failed(reason),
        (Ok(_), None) => {
            CaseStatus::Failed(format!("the element is not listed in {OUTCOMES_FILE}"))
        }
        (Ok(actual), Some(expected)) if actual == expected => CaseStatus::Passed,
        (Ok(actual), Some(expected)) => CaseStatus::Failed(format!(
            "the outcome is {actual}, {OUTCOMES_FILE} expects {expected} (OSS-2.7b)"
        )),
    }
}

/// The load options of OSS-2.7: the development line, and every dataset granted to the
/// authenticated user, because the fixtures declare no access (DEV-4).
fn load_options() -> LoadOptions {
    LoadOptions {
        ossie_format: OssieFormat::Development,
        grant_authenticated_to_all: true,
        ..LoadOptions::default()
    }
}

/// What `migrate` returns for `model`.
fn migrated(model: &[u8], options: &LoadOptions) -> Migrated {
    match migrate(model, options) {
        Ok(report) => serde_json::to_value(&report.model)
            .map(|tree| (tree, report.changes.is_empty()))
            .map_err(|error| error.to_string()),
        Err(error) => Err(first_code(&error.errors)),
    }
}

/// What `describe` lists for `model`, and the pointers of the `validate` warnings in it.
fn described(
    model: &[u8],
    catalog: &[u8],
    options: &LoadOptions,
    security_context: &Value,
) -> Described {
    let warning_pointers = validate(model, catalog, options)
        .warnings
        .into_iter()
        .filter_map(|warning| warning.location)
        .filter(|location| location.document == InputDocument::Model)
        .map(|location| location.pointer)
        .collect();
    let context = security_context.to_string();
    let listed = load(model, catalog, None, options).ok().and_then(|handle| {
        match describe(&handle, context.as_bytes()) {
            DescribeResult::Description(description) => Some(
                description
                    .datasets
                    .iter()
                    .flat_map(|dataset| dataset.fields.iter().map(|field| field.reference.clone()))
                    .chain(
                        description
                            .metrics
                            .iter()
                            .map(|metric| metric.reference.clone()),
                    )
                    .collect(),
            ),
            DescribeResult::Error(_) => None,
        }
    });
    Described {
        listed,
        warning_pointers,
    }
}

fn first_code(errors: &[menura_core::Diagnostic]) -> String {
    errors
        .first()
        .map_or_else(String::new, |error| error.code.clone())
}
