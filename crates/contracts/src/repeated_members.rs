//! Repeated member names in a JSON document (CON-1).
//!
//! A JSON reader keeps one value of a member name repeated in an object and drops the others
//! silently. A JSON input document that repeats a member name in one object, at any depth, is
//! not valid JSON (RFC 7493 section 2.3); this module finds the first such name in text order.
//! Names are compared after unescaping, code point by code point.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::hashing::HashSet;

/// Checks that `text` is JSON in which no object repeats a member name.
///
/// # Errors
///
/// The [`serde_json::Error`] of the first syntax error or repeated member name, in text order,
/// with its line and column.
pub(crate) fn check_unique_members(text: &str) -> Result<(), serde_json::Error> {
    serde_json::from_str::<UniqueMembers>(text).map(|_| ())
}

/// A JSON value read only to check that its objects do not repeat a member name.
struct UniqueMembers;

impl<'de> Deserialize<'de> for UniqueMembers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueMembersVisitor)
    }
}

/// Reads every value, and refuses an object that repeats a member name.
struct UniqueMembersVisitor;

impl<'de> Visitor<'de> for UniqueMembersVisitor {
    type Value = UniqueMembers;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E: de::Error>(self) -> Result<UniqueMembers, E> {
        Ok(UniqueMembers)
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<UniqueMembers, E> {
        Ok(UniqueMembers)
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<UniqueMembers, E> {
        Ok(UniqueMembers)
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<UniqueMembers, E> {
        Ok(UniqueMembers)
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<UniqueMembers, E> {
        Ok(UniqueMembers)
    }

    fn visit_str<E: de::Error>(self, _: &str) -> Result<UniqueMembers, E> {
        Ok(UniqueMembers)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<UniqueMembers, A::Error> {
        while items.next_element::<UniqueMembers>()?.is_some() {}
        Ok(UniqueMembers)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<UniqueMembers, A::Error> {
        let mut names = HashSet::default();
        while let Some(name) = members.next_key::<String>()? {
            if names.contains(&name) {
                return Err(de::Error::custom(format!(
                    "the member name `{name}` is repeated in one object"
                )));
            }
            members.next_value::<UniqueMembers>()?;
            names.insert(name);
        }
        Ok(UniqueMembers)
    }
}
