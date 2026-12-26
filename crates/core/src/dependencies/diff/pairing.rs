//! The pairing and classification of the entries of one kind (SID-5.1 to SID-5.3).

use std::collections::BTreeMap;

use menura_contracts::Sha256Hash;
use menura_contracts::types::dependencies::{ChangeKind, ModelChange, Rename};

/// What `diff` reads of one entry of a model-dependency document (DEP-4.1).
pub(super) struct Entry<'document> {
    /// The entry's `object`.
    pub(super) object: &'document str,
    /// The entry's `definition_hash`.
    pub(super) definition_hash: &'document Sha256Hash,
    /// The entry's `id`, when it has one.
    pub(super) id: Option<&'document str>,
}

/// The changes between the entries `old` and `new` of one kind, in no particular order.
///
/// Entries are paired by id (SID-5.1), then by `object` (SID-5.2), and each pair and each
/// entry left unpaired is classified (SID-5.3).
pub(super) fn kind_changes(old: &[Entry<'_>], new: &[Entry<'_>]) -> Vec<ModelChange> {
    let mut partner_of_old = pairs_by_id(old, new);
    let mut paired_new = vec![false; new.len()];
    for partner in partner_of_old.iter().flatten() {
        if let Some(paired) = paired_new.get_mut(*partner) {
            *paired = true;
        }
    }
    pair_by_object(old, new, &mut partner_of_old, &mut paired_new);
    let mut changes = Vec::new();
    for (old_entry, partner) in old.iter().zip(&partner_of_old) {
        match partner.and_then(|index| new.get(index)) {
            Some(new_entry) => changes.extend(pair_changes(old_entry, new_entry)),
            None => changes.push(plain_change(old_entry, ChangeKind::Removed)),
        }
    }
    for (new_entry, paired) in new.iter().zip(&paired_new) {
        if !paired {
            changes.push(plain_change(new_entry, ChangeKind::Added));
        }
    }
    changes
}

/// For each entry of `old`, the index of the entry of `new` it is paired with by id: an id
/// carried by exactly one entry of each list (SID-5.1), compared exactly (SID-2.3).
fn pairs_by_id(old: &[Entry<'_>], new: &[Entry<'_>]) -> Vec<Option<usize>> {
    let old_ids = unique_ids(old);
    let new_ids = unique_ids(new);
    old.iter()
        .map(|entry| {
            let id = entry.id?;
            old_ids.get(id).copied().flatten()?;
            new_ids.get(id).copied().flatten()
        })
        .collect()
}

/// Each id of `entries`, with the index of the one entry that carries it, or `None` when more
/// than one entry carries it (SID-5.1).
fn unique_ids<'document>(entries: &[Entry<'document>]) -> BTreeMap<&'document str, Option<usize>> {
    let mut ids: BTreeMap<&str, Option<usize>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if let Some(id) = entry.id {
            ids.entry(id)
                .and_modify(|carrier| *carrier = None)
                .or_insert(Some(index));
        }
    }
    ids
}

/// Pairs each entry of `old` left unpaired with the first entry of `new` left unpaired that
/// has the same `object`, unless both carry an id (SID-5.2, SID-3.2, SID-3.3).
fn pair_by_object(
    old: &[Entry<'_>],
    new: &[Entry<'_>],
    partner_of_old: &mut [Option<usize>],
    paired_new: &mut [bool],
) {
    let mut unpaired_new: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, entry) in new.iter().enumerate().rev() {
        if paired_new.get(index) == Some(&false) {
            unpaired_new.insert(entry.object, index);
        }
    }
    for (old_entry, partner) in old.iter().zip(partner_of_old.iter_mut()) {
        if partner.is_some() {
            continue;
        }
        let Some(&index) = unpaired_new.get(old_entry.object) else {
            continue;
        };
        if old_entry.id.is_some() && new.get(index).is_some_and(|entry| entry.id.is_some()) {
            continue;
        }
        unpaired_new.remove(old_entry.object);
        *partner = Some(index);
        if let Some(paired) = paired_new.get_mut(index) {
            *paired = true;
        }
    }
}

/// The changes of a pair (SID-5.3): none or `changed` for one `object`, the two entries of a
/// rename for two.
fn pair_changes(old: &Entry<'_>, new: &Entry<'_>) -> Vec<ModelChange> {
    let definition_changed = old.definition_hash != new.definition_hash;
    if old.object == new.object {
        return if definition_changed {
            vec![plain_change(old, ChangeKind::Changed)]
        } else {
            Vec::new()
        };
    }
    vec![
        renamed(
            old.object,
            ChangeKind::Removed,
            new.object,
            definition_changed,
        ),
        renamed(
            new.object,
            ChangeKind::Added,
            old.object,
            definition_changed,
        ),
    ]
}

fn plain_change(entry: &Entry<'_>, change: ChangeKind) -> ModelChange {
    ModelChange::new(entry.object, change)
}

fn renamed(
    object: &str,
    change: ChangeKind,
    counterpart: &str,
    definition_changed: bool,
) -> ModelChange {
    let mut model_change = ModelChange::new(object, change);
    model_change.rename = Some(Rename::new(counterpart, definition_changed));
    model_change
}
