//! The stable-id extension, in E0.c: the shape of every `id` (SID-6.1.1: `E0C-03`, `E0C-79`)
//! and the uniqueness of ids across the model (SID-2.4, SID-6.1.2: `E0C-80`).
//!
//! The `id` of a `row_access` entry is read with its policy by the security extension
//! (SCY-5.1.5), which reports one that is not a string and keeps a valid one on the
//! [`RowPolicy`] when the entry passes its own checks; a string that is not an id is reported
//! here, after the element's own id. Only the valid ids of policies, and those of the entries
//! that passed the common rules, take part in the uniqueness check. An id is never resolved and
//! changes no compilation result (SID-1.1).

mod owners;
mod syntax;

pub(crate) use syntax::is_valid_id;

use serde_json::Value as Json;

use super::diagnostic::{ExtensionCode, ExtensionDiagnostic};
use super::output::OwnEntry;
use super::security::RowPolicy;
use super::security::values::wrong_value;
use crate::hashing::HashMap;
use crate::outline::outline;
use crate::pointer::JsonPointer;
use crate::structure::SelectedModel;
use owners::{Objects, Owner};

/// The extension key of a stable id (MDL-2, SID-2).
pub(crate) const ID: &str = "id";

/// The extension key of row policies, whose entries may declare an id (SCY-4, SID-2).
const ROW_ACCESS: &str = "row_access";

/// One id taken for the uniqueness check, with the element that declares it.
struct DeclaredId<'entry> {
    /// The id, as declared.
    text: &'entry str,
    /// The element that declares it.
    owner: Owner<'entry>,
    /// The entry of ours whose `data` member declares it.
    entry: &'entry OwnEntry,
}

/// Checks every `id` of `entries`, which are in document order and passed the common rules,
/// and the ids of `policies`, in the semantic model `model`.
///
/// Returns `E0C-03` for an element's `id` that is not a string, one `E0C-79` for each string
/// that is not an id, the element's own first, then each `row_access` entry's in list order
/// (SID-6.1.1), then one `E0C-80` for every id equal, after ASCII lower-case mapping, to an
/// id taken before it (SID-6.1.2), each at the `data` member that declares it (E0C-2.6).
pub(crate) fn validate_ids(
    model: &SelectedModel<'_>,
    entries: &[OwnEntry],
    policies: &[RowPolicy],
) -> Vec<ExtensionDiagnostic> {
    let mut policies_by_data: HashMap<&JsonPointer, Vec<&RowPolicy>> = HashMap::default();
    for policy in policies {
        policies_by_data
            .entry(&policy.data)
            .or_default()
            .push(policy);
    }
    let mut errors = Vec::new();
    let mut declared = Vec::new();
    for entry in entries {
        if let Some(text) = own_id(entry, &mut errors) {
            declared.push(DeclaredId {
                text,
                owner: Owner::Element(&entry.object_pointer),
                entry,
            });
        }
        errors.extend(invalid_policy_ids(entry));
        for policy in policies_by_data
            .get(&entry.data_pointer)
            .into_iter()
            .flatten()
        {
            if let Some(text) = &policy.id {
                declared.push(DeclaredId {
                    text,
                    owner: Owner::Policy {
                        dataset: &policy.dataset,
                        name: &policy.name,
                    },
                    entry,
                });
            }
        }
    }
    errors.extend(duplicates(model, &declared));
    errors
}

/// The `id` of `entry` when it is a valid id; records `E0C-03` or `E0C-79` otherwise.
fn own_id<'entry>(
    entry: &'entry OwnEntry,
    errors: &mut Vec<ExtensionDiagnostic>,
) -> Option<&'entry str> {
    let value = entry.extensions.get(ID)?;
    let (code, message) = match value.as_str() {
        Some(text) if is_valid_id(text) => return Some(text),
        Some(text) => (ExtensionCode::InvalidId, invalid_id_message(text, "`id`")),
        None => wrong_value("`id`", value, "a string"),
    };
    errors.push(at_entry(entry, code, message));
    None
}

/// One `E0C-79` for each `row_access` entry of `entry` whose `id` is a string that is not an
/// id, in list order (SID-6.1.1, SCY-5.1.5).
fn invalid_policy_ids(entry: &OwnEntry) -> Vec<ExtensionDiagnostic> {
    let Some(Json::Array(items)) = entry.extensions.get(ROW_ACCESS) else {
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let text = item.get(ID)?.as_str()?;
            (!is_valid_id(text)).then(|| {
                let what = format!("the `id` of item {index} of `row_access`");
                at_entry(
                    entry,
                    ExtensionCode::InvalidId,
                    invalid_id_message(text, &what),
                )
            })
        })
        .collect()
}

/// The message of `E0C-79` for the id `text` of `what`.
fn invalid_id_message(text: &str, what: &str) -> String {
    format!(
        "{what} {text:?} is not an id: 1 to 128 ASCII letters, digits, `.`, `_`, `:` or `-`, \
         starting with a letter or a digit"
    )
}

/// One `E0C-80` for every id of `declared` equal, after ASCII lower-case mapping, to an id
/// before it, naming the id and the `object` of the first element that declares it.
fn duplicates(model: &SelectedModel<'_>, declared: &[DeclaredId<'_>]) -> Vec<ExtensionDiagnostic> {
    let mut first: HashMap<String, &DeclaredId<'_>> = HashMap::default();
    let mut repeated = Vec::new();
    for id in declared {
        match first.get(&id.text.to_ascii_lowercase()) {
            Some(earlier) => repeated.push((id, *earlier)),
            None => {
                first.insert(id.text.to_ascii_lowercase(), id);
            }
        }
    }
    if repeated.is_empty() {
        return Vec::new();
    }
    let objects = Objects::new(&outline(model.node, &model.pointer));
    repeated
        .into_iter()
        .map(|(id, earlier)| {
            let message = format!(
                "the id {:?} is already declared by `{}` as {:?}; ids are unique in the model, \
                 whatever their case",
                id.text,
                objects.object(earlier.owner),
                earlier.text
            );
            at_entry(id.entry, ExtensionCode::DuplicateId, message)
        })
        .collect()
}

/// A diagnostic at the `data` member of `entry` (E0C-2.6).
fn at_entry(entry: &OwnEntry, code: ExtensionCode, message: String) -> ExtensionDiagnostic {
    ExtensionDiagnostic {
        code,
        pointer: entry.data_pointer.clone(),
        location: entry.location,
        message,
    }
}

#[cfg(test)]
mod tests;
