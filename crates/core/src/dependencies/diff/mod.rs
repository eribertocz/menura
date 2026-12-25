//! The public function `diff` (DEP-4, SID-5): which elements two model-dependency documents
//! add, remove, change or rename.

mod pairing;

use std::cmp::Ordering;

use menura_contracts::ContractKind;
use menura_contracts::types::compiled_plan::{
    CompileErrorContract, CompileErrorDocument, CompileErrorMembers,
};
use menura_contracts::types::dependencies::{
    ChangeKind, ElementDependencies, MetricDependencies, ModelChange, ModelDependenciesDocument,
    ModelDiffContract, ModelDiffDocument, ModelDiffMembers,
};

use crate::producer::producer;
use crate::stop::Stop;
use pairing::{Entry, kind_changes};

/// The diff of `old` and `new`, two model-dependency documents as `dependencies` produces them
/// (DEP-4.1). It reads only `model_hash` and the `object`, `definition_hash` and `id` of each
/// entry.
///
/// Kind by kind, entries are paired by an id carried once in each document (SID-5.1), then by
/// `object` unless both entries carry an id (SID-5.2). A pair with one `object` is `changed`
/// when its definition hashes differ; a pair with two objects is a rename, listed as a
/// `removed` and an `added` entry linked to each other; an entry left unpaired is `removed` or
/// `added` (SID-5.3). Without ids this is DEP-4.2 (SID-5.6). `changes` is ordered by kind, then
/// by `object`, with `removed` before `added` for one `object` (DEP-4.3, SID-5.5): two
/// documents of the same model give `changes: []`.
///
/// # Errors
///
/// A [`CompileErrorDocument`] with an internal error when the build has no valid producer.
pub fn diff(
    old: &ModelDependenciesDocument,
    new: &ModelDependenciesDocument,
) -> Result<ModelDiffDocument, CompileErrorDocument> {
    let producer = producer().map_err(|error| {
        CompileErrorDocument::from(CompileErrorMembers {
            contract: CompileErrorContract::CompileError,
            contract_version: ContractKind::CompileError.latest_version(),
            errors: vec![Stop::from(error).into_diagnostic()],
            warnings: Vec::new(),
        })
    })?;
    let mut changes: Vec<ModelChange> = [
        kind_changes(&elements(&old.datasets), &elements(&new.datasets)),
        kind_changes(&elements(&old.relationships), &elements(&new.relationships)),
        kind_changes(&elements(&old.fields), &elements(&new.fields)),
        kind_changes(&metrics(&old.metrics), &metrics(&new.metrics)),
        kind_changes(&elements(&old.policies), &elements(&new.policies)),
    ]
    .concat();
    changes.sort_by(compare_changes);
    Ok(ModelDiffDocument::from(ModelDiffMembers {
        contract: ModelDiffContract::ModelDiff,
        contract_version: ContractKind::ModelDiff.latest_version(),
        producer,
        old_model_hash: old.model_hash.clone(),
        new_model_hash: new.model_hash.clone(),
        changes,
    }))
}

fn elements(entries: &[ElementDependencies]) -> Vec<Entry<'_>> {
    entries
        .iter()
        .map(|entry| Entry {
            object: &entry.object,
            definition_hash: &entry.definition_hash,
            id: entry.id.as_deref(),
        })
        .collect()
}

fn metrics(entries: &[MetricDependencies]) -> Vec<Entry<'_>> {
    entries
        .iter()
        .map(|entry| Entry {
            object: &entry.object,
            definition_hash: &entry.definition_hash,
            id: entry.id.as_deref(),
        })
        .collect()
}

/// DEP-4.3 order, then `removed` before `added` for one `object` (SID-5.5).
fn compare_changes(left: &ModelChange, right: &ModelChange) -> Ordering {
    compare_objects(&left.object, &right.object)
        .then_with(|| change_rank(left.change).cmp(&change_rank(right.change)))
}

/// One `object` is listed at most `removed` then `added`, or once `changed` (SID-5.5).
fn change_rank(change: ChangeKind) -> u8 {
    match change {
        ChangeKind::Removed => 0,
        ChangeKind::Changed => 1,
        ChangeKind::Added | _ => 2,
    }
}

/// DEP-4.3 order: by kind (`dataset`, `relationship`, `field`, `metric`, `policy`), then by
/// the name parts of `object` in CON-5 order, as DEP-3.2 orders each list.
fn compare_objects(left: &str, right: &str) -> Ordering {
    let key = |object: &str| {
        let (kind, name) = object.split_once(':').unwrap_or((object, ""));
        let rank = match kind {
            "dataset" => 0,
            "relationship" => 1,
            "field" => 2,
            "metric" => 3,
            _ => 4,
        };
        (rank, name.split('.').map(str::to_owned).collect::<Vec<_>>())
    };
    key(left).cmp(&key(right))
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::compare_objects;

    #[test]
    fn dep_4_3_changes_are_ordered_by_kind_then_by_name_parts() {
        assert_eq!(
            compare_objects("field:A.B", "relationship:A"),
            Ordering::Greater
        );
        assert_eq!(compare_objects("metric:A", "metric:A.B"), Ordering::Less);
        assert_eq!(compare_objects("field:A.Z", "field:A_B.A"), Ordering::Less);
    }
}
