//! A vector with at least one item, for the plan fields a rule requires to be non-empty, such as
//! the key pairs of a `Join` (E4-3.2): an empty one cannot be built, so no later stage checks.

use std::ops::Deref;

/// A vector with at least one item, in order. It reads as a slice.
///
/// ```
/// use menura_representations::non_empty::NonEmpty;
///
/// assert!(NonEmpty::<u8>::new(Vec::new()).is_none());
/// let items = NonEmpty::new(vec![1, 2]).expect("two items");
/// assert_eq!(items.first(), Some(&1));
/// assert_eq!(items.len(), 2);
/// assert_eq!(items.as_slice(), &[1, 2]);
/// assert_eq!(NonEmpty::one(7).into_vec(), vec![7]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NonEmpty<Item>(Vec<Item>);

impl<Item> NonEmpty<Item> {
    /// `items`, when there is at least one; `None` otherwise.
    #[must_use]
    pub fn new(items: Vec<Item>) -> Option<Self> {
        (!items.is_empty()).then_some(Self(items))
    }

    /// The vector of the one item `item`.
    #[must_use]
    pub fn one(item: Item) -> Self {
        Self(vec![item])
    }

    /// The items, as a slice.
    #[must_use]
    pub fn as_slice(&self) -> &[Item] {
        &self.0
    }

    /// The items, as a vector.
    #[must_use]
    pub fn into_vec(self) -> Vec<Item> {
        self.0
    }
}

impl<Item> Deref for NonEmpty<Item> {
    type Target = [Item];

    fn deref(&self) -> &[Item] {
        &self.0
    }
}

impl<'items, Item> IntoIterator for &'items NonEmpty<Item> {
    type Item = &'items Item;
    type IntoIter = std::slice::Iter<'items, Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::NonEmpty;

    #[test]
    fn e4_3_2_a_non_empty_vector_refuses_no_items_and_keeps_its_order() {
        assert_eq!(NonEmpty::<u8>::new(Vec::new()), None);
        let items = NonEmpty::new(vec![3, 1, 2]).expect("three items");
        assert_eq!(items.as_slice(), &[3, 1, 2]);
        assert_eq!((&items).into_iter().copied().collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!(items.iter().max(), Some(&3));
        assert_eq!(items.into_vec(), vec![3, 1, 2]);
        assert_eq!(NonEmpty::one('a').as_slice(), &['a']);
    }
}
