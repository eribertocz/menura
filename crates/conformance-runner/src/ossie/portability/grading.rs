//! The outcome of one element through `migrate` and through `describe` (OSS-2.7a), graded from
//! what the two functions, and `validate`, return for its fixture.

use std::collections::BTreeSet;

use serde_json::Value;

use super::manifest::{Element, ElementKind};
use super::outcomes::Outcome;

/// Where an element is in its fixture: the JSON Pointer of the field or metric.
///
/// `None` when the fixture has no such element.
#[must_use]
pub fn element_pointer(fixture: &Value, element: &Element) -> Option<String> {
    match (element.kind, element.metrics_in.as_deref()) {
        (ElementKind::Field, _) => {
            let (dataset, field) = element.name.split_once('.')?;
            let (index, dataset) = position(&fixture["datasets"], dataset)?;
            let (field_index, _) = position(&dataset["fields"], field)?;
            Some(format!("/datasets/{index}/fields/{field_index}"))
        }
        (ElementKind::Metric, Some(dataset)) => {
            let (_, metric) = element.name.split_once('.')?;
            let (index, dataset) = position(&fixture["datasets"], dataset)?;
            let (metric_index, _) = position(&dataset["metrics"], metric)?;
            Some(format!("/datasets/{index}/metrics/{metric_index}"))
        }
        (ElementKind::Metric, None) => {
            let (index, _) = position(&fixture["metrics"], &element.name)?;
            Some(format!("/metrics/{index}"))
        }
    }
}

/// The position and the value of the item of the list `list` named `name`.
fn position<'list>(list: &'list Value, name: &str) -> Option<(usize, &'list Value)> {
    list.as_array()?.iter().enumerate().find(|(_, item)| {
        item["name"]
            .as_str()
            .is_some_and(|written| written.eq_ignore_ascii_case(name))
    })
}

/// What `migrate` returned for a fixture: its report's `model` and whether its `changes` is
/// empty, or the refusal.
pub type Migrated = Result<(Value, bool), String>;

/// The outcome through `migrate` of the element at `pointer` of `fixture` (OSS-2.7a):
/// `PORTABLE` when the report's `model` holds the element's `expression.sql` with the same text
/// and `changes` is empty, `REJECTED` when `migrate` refuses the fixture.
///
/// # Errors
///
/// Any other report is a failure of MIG-3.3, returned with its reason.
pub fn migrate_outcome(
    migrated: &Migrated,
    fixture: &Value,
    pointer: &str,
) -> Result<Outcome, String> {
    let Ok((model, unchanged)) = migrated else {
        return Ok(Outcome::Rejected);
    };
    if !unchanged {
        return Err(
            "`migrate` reports changes for a fixture with no deprecated form (MIG-3.3)".to_owned(),
        );
    }
    let sql_pointer = format!("{pointer}/expression/sql");
    let written = fixture.pointer(&sql_pointer);
    if written.is_some() && model.pointer(&sql_pointer) == written {
        Ok(Outcome::Portable)
    } else {
        Err(format!(
            "the report's model does not hold `{sql_pointer}` as written (MIG-3.3)"
        ))
    }
}

/// What `describe` and `validate` returned for a fixture: the references the description lists,
/// fields and metrics, or `None` when the load fails; and the pointers of the `validate`
/// warnings located in the model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Described {
    /// The `reference` of every listed field and metric, or `None` when the load fails.
    pub listed: Option<BTreeSet<String>>,
    /// The JSON Pointer of every warning `validate` locates in the model.
    pub warning_pointers: Vec<String>,
}

/// The outcome through `describe` of `element`, at `pointer` of its fixture (OSS-2.7a):
/// `PORTABLE` when the description lists it, `DROPPED_DIAGNOSED` when it is omitted and
/// `validate` reports a warning located at it or inside it, `DROPPED_SILENT` when it is
/// omitted without one, `REJECTED` when the load fails.
#[must_use]
pub fn describe_outcome(described: &Described, element: &Element, pointer: &str) -> Outcome {
    let Some(listed) = &described.listed else {
        return Outcome::Rejected;
    };
    if listed
        .iter()
        .any(|reference| reference.eq_ignore_ascii_case(&element.name))
    {
        return Outcome::Portable;
    }
    let inside = format!("{pointer}/");
    let diagnosed = described
        .warning_pointers
        .iter()
        .any(|warning| warning == pointer || warning.starts_with(&inside));
    if diagnosed {
        Outcome::DroppedDiagnosed
    } else {
        Outcome::DroppedSilent
    }
}

#[cfg(test)]
#[path = "grading_tests.rs"]
mod tests;
