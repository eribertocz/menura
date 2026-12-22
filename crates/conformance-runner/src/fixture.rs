//! The fixtures of one model folder (CS-1) that the runner needs to prepare a database.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{RunnerError, RunnerErrorKind};

/// What the runner reads from `conformance/models/<model-name>/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFixture {
    /// Every relation `source` of `catalog-schema.json`, in file order.
    pub sources: Vec<String>,
    /// The text of `data.sql`.
    pub data_script: String,
}

#[derive(Deserialize)]
struct CatalogSchema {
    relations: Vec<CatalogRelation>,
}

#[derive(Deserialize)]
struct CatalogRelation {
    source: String,
}

impl ModelFixture {
    /// Reads the fixtures of the model folder `folder`.
    ///
    /// # Errors
    ///
    /// Returns a [`RunnerError`] when `catalog-schema.json` or `data.sql` cannot be read, or the
    /// catalog schema has no `relations` list of objects with a `source`.
    pub fn read(folder: &Path) -> Result<Self, RunnerError> {
        let catalog_path = folder.join("catalog-schema.json");
        let catalog_text = read_text(&catalog_path)?;
        let catalog: CatalogSchema = serde_json::from_str(&catalog_text).map_err(|error| {
            RunnerError::new(RunnerErrorKind::Malformed(error.to_string()), &catalog_path)
        })?;
        let data_script = read_text(&folder.join("data.sql"))?;
        Ok(Self {
            sources: catalog
                .relations
                .into_iter()
                .map(|relation| relation.source)
                .collect(),
            data_script,
        })
    }

    /// The names of the databases to attach before `data.sql` runs (CS-4.2): the first part of
    /// every three-part source, sorted and without repetition.
    #[must_use]
    pub fn attached_databases(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .sources
            .iter()
            .filter_map(|source| database_of(source))
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }
}

/// The path of a security context file of a model folder (CS-2 `security_context`).
#[must_use]
pub fn security_context_path(folder: &Path, file_name: &str) -> PathBuf {
    folder.join("contexts").join(file_name)
}

/// The first part of a three-part source (`catalog.schema.table`), or `None` otherwise.
fn database_of(source: &str) -> Option<String> {
    match <[String; 3]>::try_from(source_parts(source)) {
        Ok([database, _, _]) => Some(database),
        Err(_) => None,
    }
}

/// The parts of a relation `source` read as an SQL qualified name (E6-4.3): split at each `.`
/// outside double quotes, each quoted part without its quotes and with every doubled `"` read
/// as one, so the canonical text of a table source (OSS-5.6), `"main"."a.b"`, has the parts
/// `main` and `a.b`.
#[must_use]
pub fn source_parts(source: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut characters = source.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' if quoted && characters.peek() == Some(&'"') => {
                characters.next();
                current.push('"');
            }
            '"' => quoted = !quoted,
            '.' if !quoted => parts.push(std::mem::take(&mut current)),
            other => current.push(other),
        }
    }
    parts.push(current);
    parts
}

/// Reads a UTF-8 file of the conformance directory.
///
/// # Errors
///
/// Returns [`RunnerErrorKind::Unreadable`] when the file cannot be read.
pub(crate) fn read_text(path: &Path) -> Result<String, RunnerError> {
    fs::read_to_string(path)
        .map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), path))
}

/// Reads the file at `path` as bytes.
pub(crate) fn read_bytes(path: &Path) -> Result<Vec<u8>, RunnerError> {
    fs::read(path).map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(sources: &[&str]) -> ModelFixture {
        ModelFixture {
            sources: sources.iter().map(|source| (*source).to_owned()).collect(),
            data_script: String::new(),
        }
    }

    #[test]
    fn cs_4_2_attaches_the_first_part_of_three_part_sources_once() {
        let fixture = fixture(&["shop.main.orders", "shop.main.balances", "hr.main.staff"]);
        assert_eq!(fixture.attached_databases(), vec!["hr", "shop"]);
    }

    #[test]
    fn oss_5_6_reads_the_parts_of_a_canonical_text() {
        assert_eq!(source_parts("\"main\".\"a.b\""), ["main", "a.b"]);
        assert_eq!(source_parts("\"a\"\"q\".b"), ["a\"q", "b"]);
        assert_eq!(source_parts("shop.main.orders"), ["shop", "main", "orders"]);
        let fixture = fixture(&["\"a\".\"b\".\"c\""]);
        assert_eq!(fixture.attached_databases(), vec!["a"]);
    }

    #[test]
    fn cs_4_2_attaches_nothing_for_two_part_sources() {
        let fixture = fixture(&["main.orders"]);
        assert!(fixture.attached_databases().is_empty());
    }
}
