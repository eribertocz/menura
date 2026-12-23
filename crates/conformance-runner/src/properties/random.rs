//! The pseudo-random generator of the generated inputs (T9): `SplitMix64`, written here so that
//! a seed gives the same sequence on every platform and toolchain, with no Cargo dependency.

/// A `SplitMix64` generator. Only integer arithmetic with wrapping is used, so the sequence of a
/// seed never depends on the platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Random {
    state: u64,
}

impl Random {
    /// A generator started from `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The generator of the input set `index` of `seed`: each input set has its own stream, so
    /// that one input set is regenerated from its seed and index alone (T9).
    #[must_use]
    pub fn for_input_set(seed: u64, index: u64) -> Self {
        let mut mixer = Self::new(seed);
        let base = mixer.next_u64();
        Self::new(base ^ index.wrapping_mul(0xD1B5_4A32_D192_ED03))
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// A number in `0..bound`, or `0` when `bound` is `0`.
    pub fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        let bound = u64::try_from(bound).unwrap_or(u64::MAX);
        usize::try_from(self.next_u64() % bound).unwrap_or(0)
    }

    /// A number in `low..=high`.
    pub fn between(&mut self, low: usize, high: usize) -> usize {
        low + self.below(high.saturating_sub(low) + 1)
    }

    /// `true` with a probability of `numerator` in `denominator`.
    pub fn chance(&mut self, numerator: usize, denominator: usize) -> bool {
        self.below(denominator) < numerator
    }

    /// One item of `items`, or `None` when it is empty.
    pub fn pick<'items, T>(&mut self, items: &'items [T]) -> Option<&'items T> {
        items.get(self.below(items.len()))
    }

    /// The items of `items` each kept with a probability of one half, in order.
    pub fn subset<T: Clone>(&mut self, items: &[T]) -> Vec<T> {
        items
            .iter()
            .filter(|_| self.chance(1, 2))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t9_the_sequence_of_a_seed_is_fixed() {
        let mut random = Random::new(1);
        let values: Vec<u64> = (0..3).map(|_| random.next_u64()).collect();
        assert_eq!(
            values,
            [
                0x910A_2DEC_8902_5CC1,
                0xBEEB_8DA1_658E_EC67,
                0xF893_A2EE_FB32_555E
            ]
        );
    }

    #[test]
    fn t9_input_sets_of_one_seed_have_their_own_streams() {
        let first = Random::for_input_set(1, 0).next_u64();
        let second = Random::for_input_set(1, 1).next_u64();
        assert_ne!(first, second);
        assert_eq!(first, Random::for_input_set(1, 0).next_u64());
    }

    #[test]
    fn t9_below_stays_in_range() {
        let mut random = Random::new(7);
        assert!((0..1000).all(|_| random.below(6) < 6));
        assert_eq!(random.below(0), 0);
        assert!((0..100).all(|_| (2..=4).contains(&random.between(2, 4))));
    }
}
