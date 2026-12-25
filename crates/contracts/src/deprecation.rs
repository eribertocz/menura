//! Deprecation warnings and the Menura version that removes the deprecated form (CON-6.1,
//! CON-6.2).

use std::fmt;

use serde::{Deserialize, Serialize};

/// The Menura version that removes a deprecated form: a major version, written `MAJOR.0.0`
/// (CON-6.2), the `removal` member of a deprecation warning.
///
/// ```
/// use menura_contracts::RemovalVersion;
///
/// let removal = RemovalVersion::parse("2.0.0").unwrap();
/// assert_eq!(removal.major(), 2);
/// assert_eq!(removal.to_string(), "2.0.0");
/// assert!(RemovalVersion::parse("2.1.0").is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[non_exhaustive]
pub struct RemovalVersion {
    major: u16,
}

/// The version that removes every form deprecated in Menura 1.x: the next major version,
/// 2.0.0 (CON-6.1).
pub const REMOVAL_IN_MENURA_2: RemovalVersion = RemovalVersion { major: 2 };

/// The codes of the deprecation warnings of Menura 1.x (CON-6.2): only these carry `removal`.
const DEPRECATION_CODES: [&str; 7] = [
    "WCAT-05", "W0C-02", "WQRY-01", "WQRY-02", "W0B-04", "W0C-03", "WQRY-03",
];

impl RemovalVersion {
    /// The major version.
    #[must_use]
    pub fn major(self) -> u16 {
        self.major
    }

    /// Reads `MAJOR.0.0`, with no leading zero in `MAJOR`; `None` for any other text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let written = text.strip_suffix(".0.0")?;
        let major: u16 = written.parse().ok()?;
        // Written back, the number is the text only without a sign or a leading zero.
        (major.to_string() == written).then_some(Self { major })
    }
}

/// The `removal` of the warning `code`: [`REMOVAL_IN_MENURA_2`] for a deprecation warning of
/// Menura 1.x (CON-6.2), `None` for every other code.
///
/// ```
/// use menura_contracts::{REMOVAL_IN_MENURA_2, removal_of};
///
/// assert_eq!(removal_of("WQRY-01"), Some(REMOVAL_IN_MENURA_2));
/// assert_eq!(removal_of("W0D-01"), None);
/// ```
#[must_use]
pub fn removal_of(code: &str) -> Option<RemovalVersion> {
    DEPRECATION_CODES
        .contains(&code)
        .then_some(REMOVAL_IN_MENURA_2)
}

impl fmt::Display for RemovalVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.0.0", self.major)
    }
}

impl TryFrom<String> for RemovalVersion {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or_else(|| format!("`{text}` is not a version MAJOR.0.0"))
    }
}

impl From<RemovalVersion> for String {
    fn from(version: RemovalVersion) -> Self {
        version.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn con_6_1_every_form_deprecated_in_menura_1_is_removed_in_2_0_0() {
        for code in DEPRECATION_CODES {
            let removal = removal_of(code).map(String::from);
            assert_eq!(removal.as_deref(), Some("2.0.0"), "{code}");
        }
        assert_eq!(REMOVAL_IN_MENURA_2.major(), 2);
    }

    #[test]
    fn con_6_2_only_the_deprecation_warnings_have_a_removal() {
        for code in ["WCAT-05", "W0C-02", "WQRY-01"] {
            assert_eq!(removal_of(code), Some(REMOVAL_IN_MENURA_2), "{code}");
        }
        for code in ["W0D-01", "WCAT-01", "W0C-01", "E_NAME_NOT_FOUND"] {
            assert_eq!(removal_of(code), None, "{code}");
        }
    }

    #[test]
    fn con_6_2_the_removal_is_written_major_dot_zero_dot_zero() {
        assert_eq!(
            serde_json::to_string(&REMOVAL_IN_MENURA_2).unwrap(),
            "\"2.0.0\""
        );
        for text in ["2.0.1", "2.1.0", "02.0.0", "+2.0.0", "2", ".0.0", "x.0.0"] {
            assert!(RemovalVersion::parse(text).is_none(), "{text}");
        }
        assert_eq!(
            RemovalVersion::parse("10.0.0").map(RemovalVersion::major),
            Some(10)
        );
        assert_eq!(
            RemovalVersion::parse("0.0.0").map(RemovalVersion::major),
            Some(0)
        );
        assert!(RemovalVersion::parse("70000.0.0").is_none());
    }

    #[test]
    fn con_6_2_a_removal_that_is_not_major_dot_zero_dot_zero_is_not_read() {
        assert_eq!(
            serde_json::from_str::<RemovalVersion>("\"3.0.0\"").unwrap(),
            RemovalVersion { major: 3 }
        );
        let error = serde_json::from_str::<RemovalVersion>("\"2.1.0\"").unwrap_err();
        assert!(
            error.to_string().contains("is not a version MAJOR.0.0"),
            "{error}"
        );
    }
}
