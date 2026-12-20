//! The syntax of a stable id (SID-2.2).

/// The longest id, in characters (SID-2.2).
const MAXIMUM_LENGTH: usize = 128;

/// Whether `text` is a stable id: 1 to 128 characters from the ASCII letters, digits, `.`,
/// `_`, `:` and `-`, the first a letter or a digit (`^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$`).
pub(crate) fn is_valid_id(text: &str) -> bool {
    let mut characters = text.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && text.len() <= MAXIMUM_LENGTH
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | ':' | '-')
        })
}

#[cfg(test)]
mod tests {
    use super::is_valid_id;

    #[test]
    fn sid_2_2_accepts_uuids_slugs_and_urns() {
        for id in [
            "metric-7f3c2a",
            "550e8400-e29b-41d4-a716-446655440000",
            "urn:acme:metric:42",
            "a.b_c",
            "7",
            &"a".repeat(128),
        ] {
            assert!(is_valid_id(id), "{id}");
        }
    }

    #[test]
    fn sid_2_2_rejects_other_forms() {
        for id in [
            "",
            "-lead",
            ".lead",
            "with space",
            "caf\u{e9}",
            "a/b",
            &"a".repeat(129),
        ] {
            assert!(!is_valid_id(id), "{id}");
        }
    }
}
