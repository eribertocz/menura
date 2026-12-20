//! The business-metadata extension, in E0.c: the shape and keys of every `business` value
//! (BIZ-6.1.1: `E0C-02`, `E0C-03`) and the forms of its values (BIZ-6.1.2: `E0C-81` to
//! `E0C-84`).
//!
//! `business` on a relationship or on the semantic model is `E0C-05`, found by the common
//! rules (E0C-2.3). The logical type of an element with a `unit` is checked in E0.f
//! (`E0C-85`, BIZ-6.1.3). Business metadata changes no compilation result (BIZ-1.1).

mod forms;

use std::collections::BTreeSet;

use serde_json::{Map, Value as Json};

use super::diagnostic::{ExtensionCode, ExtensionDiagnostic};
use super::key_order::KeyOrder;
use super::output::{ObjectKind, OwnEntry};
use super::problems::{Problems, report};
use super::security::values::{object, required, text, wrong_value};
use forms::{is_currency, is_date, is_language_tag, is_ucum};

/// The extension key of business metadata (MDL-2, BIZ-2).
pub(crate) const BUSINESS: &str = "business";

/// The key of `business` that holds the unit of a field or metric (BIZ-2.1).
pub(crate) const UNIT: &str = "unit";

const OWNER: &str = "owner";
const CERTIFICATION: &str = "certification";
const TRANSLATIONS: &str = "translations";
const CURRENCY: &str = "currency";
const UCUM: &str = "ucum";
const STATUS: &str = "status";
const DATE: &str = "date";
const AUTHORITY: &str = "authority";
const DISPLAY_NAME: &str = "display_name";
const DESCRIPTION: &str = "description";
const SYNONYMS: &str = "synonyms";

/// The keys of `business` on a dataset, which has no unit (BIZ-2).
const DATASET_KEYS: [&str; 3] = [OWNER, CERTIFICATION, TRANSLATIONS];

/// The keys of `business` on a field or a metric (BIZ-2).
const ELEMENT_KEYS: [&str; 4] = [UNIT, OWNER, CERTIFICATION, TRANSLATIONS];

/// The values of a certification `status` (BIZ-2.3).
const STATUSES: [&str; 3] = ["draft", "certified", "deprecated"];

/// What reading one `business` value found.
#[derive(Default)]
struct Reading {
    /// The shape problems, `E0C-02` and `E0C-03`, reported once per code.
    shape: Problems,
    /// The value problems, `E0C-81` to `E0C-84`, reported once per offending value, in their
    /// order within the value (BIZ-6.1.2).
    values: Problems,
}

/// Checks the `business` value of every entry of `entries`, which are in document order.
///
/// Returns, for each entry, one diagnostic per shape code and one diagnostic per offending
/// value, all at the entry's `data` member (E0C-2.6).
pub(crate) fn validate_business(entries: &[OwnEntry]) -> Vec<ExtensionDiagnostic> {
    let mut errors = Vec::new();
    for entry in entries {
        let Some(value) = entry.extensions.get(BUSINESS) else {
            continue;
        };
        let mut reading = Reading::default();
        let order = entry.key_order.member(BUSINESS);
        read_business(value, entry.object, order, &mut reading);
        errors.extend(report(entry, reading.shape));
        errors.extend(
            reading
                .values
                .into_iter()
                .map(|(code, message)| ExtensionDiagnostic {
                    code,
                    pointer: entry.data_pointer.clone(),
                    location: entry.location,
                    message,
                }),
        );
    }
    errors
}

/// Reads one `business` value of an object of type `object_kind`, whose members are written in
/// the order `order`.
fn read_business(value: &Json, object_kind: ObjectKind, order: &KeyOrder, reading: &mut Reading) {
    let keys: &[&str] = if object_kind == ObjectKind::Dataset {
        &DATASET_KEYS
    } else {
        &ELEMENT_KEYS
    };
    let Some(members) = non_empty_object(value, "`business`", keys, &mut reading.shape) else {
        return;
    };
    if let Some(unit) = members.get(UNIT).filter(|_| keys.contains(&UNIT)) {
        read_unit(unit, order.member(UNIT), reading);
    }
    if let Some(owner) = members.get(OWNER) {
        non_empty_text(owner, "`business.owner`", &mut reading.shape);
    }
    if let Some(certification) = members.get(CERTIFICATION) {
        read_certification(certification, reading);
    }
    if let Some(translations) = members.get(TRANSLATIONS) {
        read_translations(translations, order.member(TRANSLATIONS), reading);
    }
}

/// Reads `unit`: an object with exactly one member, `currency` or `ucum`, a non-empty string of
/// its form (BIZ-2.1, BIZ-3.1, BIZ-3.2, BIZ-6.1.1); its members are checked in their written
/// order `order`.
fn read_unit(value: &Json, order: &KeyOrder, reading: &mut Reading) {
    let what = "`business.unit`";
    let Some(members) = object(value, what, &[CURRENCY, UCUM], &mut reading.shape) else {
        return;
    };
    if members.len() != 1 {
        reading.shape.push(wrong_value(
            what,
            value,
            "an object with exactly one member",
        ));
    }
    for (key, member) in order.ordered(members) {
        let (form, standard): (fn(&str) -> bool, &str) = match key {
            CURRENCY => (is_currency, "an ISO 4217 code of three upper-case letters"),
            UCUM => (
                is_ucum,
                "a UCUM code of printable ASCII characters with balanced braces",
            ),
            _ => continue,
        };
        let member_what = format!("`business.unit.{key}`");
        if let Some(code) = non_empty_text(member, &member_what, &mut reading.shape)
            && !form(code)
        {
            reading.values.push((
                ExtensionCode::InvalidUnit,
                format!("{member_what} {code:?} is not {standard}"),
            ));
        }
    }
}

/// Reads `certification`: a required `status` of its set, an optional valid `date` and an
/// optional non-empty `authority` (BIZ-2.3, BIZ-3.5).
fn read_certification(value: &Json, reading: &mut Reading) {
    let what = "`business.certification`";
    let Some(members) = object(value, what, &[STATUS, DATE, AUTHORITY], &mut reading.shape) else {
        return;
    };
    let status_what = "`business.certification.status`";
    if let Some(status) = required(members, what, STATUS, &mut reading.shape)
        && let Some(found) = text(status, status_what, &mut reading.shape)
        && !STATUSES.contains(&found)
    {
        reading.shape.push(wrong_value(
            status_what,
            status,
            "`draft`, `certified` or `deprecated`",
        ));
    }
    let date_what = "`business.certification.date`";
    if let Some(date) = members.get(DATE)
        && let Some(found) = non_empty_text(date, date_what, &mut reading.shape)
        && !is_date(found)
    {
        reading.values.push((
            ExtensionCode::InvalidCertificationDate,
            format!("{date_what} {found:?} is not a date YYYY-MM-DD from 0001-01-01 to 9999-12-31"),
        ));
    }
    if let Some(authority) = members.get(AUTHORITY) {
        non_empty_text(
            authority,
            "`business.certification.authority`",
            &mut reading.shape,
        );
    }
}

/// Reads `translations`: a non-empty object whose member names are language tags and whose
/// values are translations (BIZ-2.4, BIZ-3.4), in their written order `order`.
fn read_translations(value: &Json, order: &KeyOrder, reading: &mut Reading) {
    let what = "`business.translations`";
    let Json::Object(members) = value else {
        reading.shape.push(wrong_value(what, value, "an object"));
        return;
    };
    if members.is_empty() {
        reading
            .shape
            .push(wrong_value(what, value, "a non-empty object"));
    }
    for (tag, translation) in order.ordered(members) {
        if !is_language_tag(tag) {
            reading.values.push((
                ExtensionCode::InvalidLanguageTag,
                format!(
                    "the member {tag:?} of {what} is not a language tag such as `de`, `de-CH`, \
                     `zh-Hant-TW` or `es-419`, in its canonical case"
                ),
            ));
        }
        read_translation(tag, translation, reading);
    }
}

/// Reads the translation of the language `tag`: a non-empty object with any of a non-empty
/// `display_name`, a non-empty `description` and `synonyms` (BIZ-2.4).
fn read_translation(tag: &str, value: &Json, reading: &mut Reading) {
    let what = format!("the translation {tag:?}");
    let keys = [DISPLAY_NAME, DESCRIPTION, SYNONYMS];
    let Some(members) = non_empty_object(value, &what, &keys, &mut reading.shape) else {
        return;
    };
    for key in [DISPLAY_NAME, DESCRIPTION] {
        if let Some(member) = members.get(key) {
            non_empty_text(
                member,
                &format!("the `{key}` of {what}"),
                &mut reading.shape,
            );
        }
    }
    if let Some(synonyms) = members.get(SYNONYMS) {
        read_synonyms(synonyms, &format!("the `synonyms` of {what}"), reading);
    }
}

/// Reads `synonyms`: a non-empty list of non-empty strings, each repeated string reported
/// once as `E0C-84` (BIZ-2.4, BIZ-3.6). Strings are compared as sequences of code points.
fn read_synonyms(value: &Json, what: &str, reading: &mut Reading) {
    let expected = "a non-empty list of non-empty strings";
    let strings = value
        .as_array()
        .and_then(|items| items.iter().map(Json::as_str).collect::<Option<Vec<_>>>());
    let Some(strings) = strings else {
        reading.shape.push(wrong_value(what, value, expected));
        return;
    };
    if strings.is_empty() || strings.iter().any(|synonym| synonym.is_empty()) {
        reading.shape.push(wrong_value(what, value, expected));
    }
    let mut seen = BTreeSet::new();
    let mut reported = BTreeSet::new();
    for synonym in strings {
        if !seen.insert(synonym) && reported.insert(synonym) {
            reading.values.push((
                ExtensionCode::RepeatedSynonym,
                format!("{what} repeats {synonym:?}"),
            ));
        }
    }
}

/// The members of `value`, recording `E0C-03` when it is not an object or is empty, and
/// `E0C-02` for each key outside `keys`.
fn non_empty_object<'json>(
    value: &'json Json,
    what: &str,
    keys: &[&str],
    problems: &mut Problems,
) -> Option<&'json Map<String, Json>> {
    let members = object(value, what, keys, problems)?;
    if members.is_empty() {
        problems.push(wrong_value(what, value, "a non-empty object"));
    }
    Some(members)
}

/// The text of `value`, recording `E0C-03` when it is not a string or is empty.
fn non_empty_text<'json>(
    value: &'json Json,
    what: &str,
    problems: &mut Problems,
) -> Option<&'json str> {
    let found = text(value, what, problems)?;
    if found.is_empty() {
        problems.push(wrong_value(what, value, "a non-empty string"));
        return None;
    }
    Some(found)
}

#[cfg(test)]
mod tests;
