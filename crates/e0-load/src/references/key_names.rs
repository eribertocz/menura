//! The names of each key (E0D-2, E0D-3.1, DEV-2, OSS-5.1): `E0D-01` for a field named twice in
//! one key, and `W0D-02` for a `unique_keys` entry that restates another key.
//!
//! A key is `primary_key`, or one entry of `unique_keys`. Its names are compared after
//! normalization (E0D-1.3), in both formats: the development-line schema's `uniqueItems` on
//! these lists is this rule, checked here and never by the structure stage (OSS-5.1).

use std::collections::BTreeSet;

use super::diagnostic::ReferenceCode;
use super::finding::Finding;
use crate::hashing::{HashMap, HashSet};
use crate::names::{Name, is_malformed};
use crate::outline::{DatasetOutline, KeyOutline, ModelOutline};
use crate::pointer::JsonPointer;

/// Every finding of the keys of every dataset of `model`: one `E0D-01` per name that an earlier
/// name of the same key already names, and one `W0D-02` per `unique_keys` entry whose names are
/// the set of names of `primary_key` or of an earlier entry.
///
/// A malformed delimited name has no reading (E0D-1.4): it is reported on its own by the name
/// checks, and a key that has one is left out of the comparison of keys.
pub(crate) fn key_findings(model: &ModelOutline<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for dataset in &model.datasets {
        for key in dataset.primary_key.iter().chain(&dataset.unique_keys) {
            findings.extend(repeated_names(key));
        }
        findings.extend(restated_keys(dataset));
    }
    findings
}

/// The `E0D-01` findings of the names of `key` equal to an earlier name of it, each located at
/// the later name.
fn repeated_names(key: &KeyOutline<'_>) -> Vec<Finding> {
    let mut seen = HashSet::default();
    key.names
        .iter()
        .filter(|name| !is_malformed(name.written.text))
        .filter(|name| !seen.insert(&name.name))
        .map(|name| {
            Finding::rejecting(
                ReferenceCode::InvalidName,
                &name.written,
                format!(
                    "`{}` is named earlier in this key; a key names each field once, and names equal after normalization are the same name",
                    name.written.text
                ),
            )
        })
        .collect()
}

/// The `W0D-02` findings of the `unique_keys` entries of `dataset` that restate `primary_key`
/// or an earlier entry, each located at the entry. An entry that names a field twice, already
/// rejected with `E0D-01`, is not tested (E0D-3.1); it is still a key a later entry can
/// restate.
fn restated_keys(dataset: &DatasetOutline<'_>) -> Vec<Finding> {
    let mut earlier: HashMap<BTreeSet<&Name>, &JsonPointer> = HashMap::default();
    if let Some(primary_key) = &dataset.primary_key
        && let Some(names) = name_set(primary_key)
    {
        earlier.insert(names, &primary_key.pointer);
    }
    let mut findings = Vec::new();
    for key in &dataset.unique_keys {
        let Some(names) = name_set(key) else {
            continue;
        };
        if names.len() < key.names.len() {
            // The entry names a field twice: it is rejected with `E0D-01` and is not tested
            // for `W0D-02` (E0D-3.1).
            earlier.entry(names).or_insert(&key.pointer);
            continue;
        }
        if let Some(restated) = earlier.get(&names) {
            findings.push(Finding::warning(
                ReferenceCode::RestatedKey,
                (&key.pointer, key.location),
                format!(
                    "this unique key restates the key at `{restated}`: it names the same fields, in any order"
                ),
            ));
        } else {
            earlier.insert(names, &key.pointer);
        }
    }
    findings
}

/// The normalized names of `key`, or `None` when one of them is malformed.
fn name_set<'key>(key: &'key KeyOutline<'_>) -> Option<BTreeSet<&'key Name>> {
    key.names
        .iter()
        .map(|name| (!is_malformed(name.written.text)).then_some(&name.name))
        .collect()
}
