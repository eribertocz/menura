//! The manifest of the portability ladder, `portability/manifest.yaml` (OSS-2.7): its
//! variants, each with the fixture it reads and the elements it puts under test.

use serde::Deserialize;

use crate::error::RunnerErrorKind;

/// What an element under test is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ElementKind {
    /// A field, named `dataset.field`.
    Field,
    /// A metric: model-scoped, named by its name, or dataset-scoped, named `dataset.metric`.
    Metric,
}

/// One element a variant puts under test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// What it is.
    pub kind: ElementKind,
    /// Its name as the manifest names it, a dataset-scoped metric as `dataset.metric`
    /// (OSS-2.7a).
    pub name: String,
    /// The dataset that holds it as a dataset-scoped metric, when it is one.
    pub metrics_in: Option<String>,
}

/// One variant of a rung: a fixture and the elements under test in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// Its id, such as `M0.sum.bare`.
    pub id: String,
    /// The path of its fixture, relative to the folder of the manifest.
    pub file: String,
    /// The elements under test, in the order of the manifest.
    pub elements: Vec<Element>,
}

#[derive(Deserialize)]
struct ManifestText {
    rungs: Vec<RungText>,
}

#[derive(Deserialize)]
struct RungText {
    elements_under_test: Vec<ElementText>,
    variants: Vec<VariantText>,
}

#[derive(Deserialize)]
struct ElementText {
    kind: ElementKind,
    name: String,
}

#[derive(Deserialize)]
struct VariantText {
    id: String,
    file: String,
    #[serde(default)]
    metrics_in: Option<String>,
}

/// Parses the text of `manifest.yaml` into its variants, in the order of the manifest. A
/// variant with `metrics_in: <dataset>` carries its rung's metrics as dataset-scoped metrics of
/// that dataset, named `<dataset>.<metric>`.
///
/// # Errors
///
/// Returns [`RunnerErrorKind::Malformed`] when the text has no `rungs` with
/// `elements_under_test` and `variants` of the shape above.
pub fn parse_manifest(text: &str) -> Result<Vec<Variant>, RunnerErrorKind> {
    let manifest: ManifestText = serde_saphyr::from_str(text)
        .map_err(|error| RunnerErrorKind::Malformed(error.to_string()))?;
    Ok(manifest
        .rungs
        .iter()
        .flat_map(|rung| {
            rung.variants.iter().map(|variant| Variant {
                id: variant.id.clone(),
                file: variant.file.clone(),
                elements: rung
                    .elements_under_test
                    .iter()
                    .map(|element| element_of(element, variant.metrics_in.as_deref()))
                    .collect(),
            })
        })
        .collect())
}

fn element_of(element: &ElementText, metrics_in: Option<&str>) -> Element {
    match (element.kind, metrics_in) {
        (ElementKind::Metric, Some(dataset)) => Element {
            kind: ElementKind::Metric,
            name: format!("{dataset}.{}", element.name),
            metrics_in: Some(dataset.to_owned()),
        },
        _ => Element {
            kind: element.kind,
            name: element.name.clone(),
            metrics_in: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "outcomes: [PORTABLE]\nrungs:\n  - id: M0\n    elements_under_test:\n      - {kind: metric, name: total_amount, construct: SUM}\n      - {kind: field, name: sales.amount}\n    variants:\n      - {id: M0.q, file: m0/q.ossie.yaml, tag: OSSIE_SQL_2026}\n      - {id: M0.b, file: m0/b.ossie.yaml, metrics_in: sales}\n";

    #[test]
    fn oss_2_7a_a_dataset_scoped_metric_is_named_dataset_dot_metric() {
        let variants = parse_manifest(MANIFEST).unwrap();
        assert_eq!(variants.len(), 2);
        assert_eq!(variants[0].elements[0].name, "total_amount");
        assert_eq!(variants[0].elements[0].metrics_in, None);
        assert_eq!(variants[1].elements[0].name, "sales.total_amount");
        assert_eq!(variants[1].elements[0].metrics_in.as_deref(), Some("sales"));
        assert_eq!(variants[1].elements[1].name, "sales.amount");
        assert_eq!(variants[1].file, "m0/b.ossie.yaml");
    }
}
