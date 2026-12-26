//! The columns a branch reads, split by the `Scan` that reads them: the home `Scan` or the
//! `Scan` of one join instance (E4-4.0a, E4-4.0c). Splitting once keeps planning linear in
//! the number of join instances (R13).

use std::collections::BTreeMap;

use menura_model::internal_model::NormalizedName;

use crate::columns::source_prefix;
use crate::layout::Layout;

/// The columns of a branch by the `Scan` that reads them.
pub(crate) struct InstanceReads {
    /// The columns of the home `Scan`: those no join instance reads (E0D-3.1).
    pub(crate) home: Vec<NormalizedName>,
    /// For each join instance in path order, the columns under its prefix, in read order.
    pub(crate) instances: Vec<Vec<NormalizedName>>,
}

impl InstanceReads {
    /// The columns of `read` split by the `Scan` of `layout` that reads them. A column under
    /// the prefix of an instance goes to that instance; it is a column of the instance when
    /// the rest of its name is a field of the instance's dataset or starts with its source
    /// prefix, and every other column is read by the home `Scan`.
    pub(crate) fn split(layout: &Layout<'_>, read: &[NormalizedName]) -> Self {
        let placed = layout.instances();
        let prefixes: BTreeMap<&str, usize> = placed
            .iter()
            .enumerate()
            .map(|(index, instance)| (instance.prefix.as_str(), index))
            .collect();
        let sources: Vec<String> = placed
            .iter()
            .map(|instance| source_prefix(instance.dataset))
            .collect();
        let mut home = Vec::new();
        let mut instances = vec![Vec::new(); placed.len()];
        for name in read {
            let text = name.as_str();
            let mut owned = false;
            // Every prefix ends with `.`: the candidates are the parts of the name up to each
            // of its `.`.
            for (end, _) in text.match_indices('.') {
                let (Some(before), Some(field)) =
                    (text.get(..=end), text.get(end.saturating_add(1)..))
                else {
                    continue;
                };
                let Some(&index) = prefixes.get(before) else {
                    continue;
                };
                let (Some(instance), Some(source), Some(group)) = (
                    placed.get(index),
                    sources.get(index),
                    instances.get_mut(index),
                ) else {
                    continue;
                };
                group.push(name.clone());
                owned |= field.starts_with(source.as_str())
                    || instance
                        .dataset
                        .fields
                        .iter()
                        .any(|candidate| candidate.name.as_str() == field);
            }
            if !owned {
                home.push(name.clone());
            }
        }
        Self { home, instances }
    }
}
