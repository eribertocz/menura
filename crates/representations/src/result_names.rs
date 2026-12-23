//! The names of the result columns under the result binding of the query (QRY-8): what the
//! plan's `result_schema` writes for each column (PLN-1).

use menura_contracts::normalize_unquoted_identifier;

/// The name of one result column, and its `expression` under the JSON result binding
/// (QRY-8.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultName {
    /// The column's name in `result_schema`.
    pub name: String,
    /// The entry's reference in the spelling of the model, for a dimension or metric column
    /// under the JSON result binding; `None` otherwise.
    pub expression: Option<String>,
}

impl ResultName {
    /// The key two result names are compared by: the name after the upper-case mapping of
    /// E0D-1.1, whatever its form (E2-5.5).
    ///
    /// ```
    /// use menura_representations::result_names::ResultName;
    /// let region = ResultName { name: "Region".to_owned(), expression: None };
    /// let lower = ResultName { name: "region".to_owned(), expression: None };
    /// assert_eq!(region.key(), lower.key());
    /// ```
    #[must_use]
    pub fn key(&self) -> String {
        normalize_unquoted_identifier(&self.name)
    }
}

/// The position of the first result name equal to an earlier one, compared as E2-5.5 states,
/// with the position of that earlier one; `None` when every name is distinct.
///
/// ```
/// use menura_representations::result_names::{ResultName, first_repeated_name};
/// let name = |text: &str| ResultName { name: text.to_owned(), expression: None };
/// assert_eq!(first_repeated_name(&[name("a"), name("b"), name("A")]), Some((0, 2)));
/// assert_eq!(first_repeated_name(&[name("a"), name("b")]), None);
/// ```
#[must_use]
pub fn first_repeated_name(names: &[ResultName]) -> Option<(usize, usize)> {
    let mut seen = std::collections::BTreeMap::new();
    for (position, name) in names.iter().enumerate() {
        if let Some(earlier) = seen.insert(name.key(), position) {
            return Some((earlier, position));
        }
    }
    None
}
