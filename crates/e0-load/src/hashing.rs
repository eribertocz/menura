//! Hash maps and sets with a fixed hasher. The standard `RandomState` seeds each map from the
//! operating system, so the cost of hashing and of iteration, and with it the instruction count
//! of a load or a compilation, changed from one run to the next; R9 counts one run. No result
//! depends on the iteration order of these maps.

use std::collections::hash_map::DefaultHasher;
use std::hash::BuildHasherDefault;

/// `SipHash` with fixed keys: every map built with it hashes the same way in every run.
pub(crate) type FixedState = BuildHasherDefault<DefaultHasher>;

/// A [`std::collections::HashMap`] with [`FixedState`].
pub(crate) type HashMap<K, V> = std::collections::HashMap<K, V, FixedState>;

/// A [`std::collections::HashSet`] with [`FixedState`].
pub(crate) type HashSet<T> = std::collections::HashSet<T, FixedState>;

#[cfg(test)]
mod tests {
    use std::hash::BuildHasher;

    use super::FixedState;

    #[test]
    fn every_map_hashes_a_key_the_same_way() {
        let first = FixedState::default().hash_one("dataset");
        let second = FixedState::default().hash_one("dataset");
        assert_eq!(first, second);
    }
}
