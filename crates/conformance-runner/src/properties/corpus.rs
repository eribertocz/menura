//! The failure corpus of T10: `conformance/properties/<property>/<entry>/input.json`, each the
//! input set, reduced, of a past failure of that property, replayed before every run.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{RunnerError, RunnerErrorKind};
use crate::properties::input::InputSet;

/// The folder of the corpus under a conformance directory (CS-1).
pub const CORPUS_FOLDER: &str = "properties";

/// The file of an entry that holds its input set.
pub const INPUT_FILE: &str = "input.json";

/// One entry of the corpus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The entry, as `<property>/<entry>`.
    pub name: String,
    /// Its input set.
    pub input: InputSet,
}

/// Every entry of the corpus folder `<conformance>/properties/<folder>/`, in name order; none
/// when the folder does not exist.
///
/// # Errors
///
/// Returns a [`RunnerError`] when a folder or an `input.json` cannot be read or is not an
/// input set.
pub fn entries(conformance_directory: &Path, folder: &str) -> Result<Vec<Entry>, RunnerError> {
    let directory = conformance_directory.join(CORPUS_FOLDER).join(folder);
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(&directory)
        .map_err(|error| io_error(error, &directory))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let file = path.join(INPUT_FILE);
            let text = fs::read_to_string(&file).map_err(|error| io_error(error, &file))?;
            let input = serde_json::from_str(&text).map_err(|error| {
                RunnerError::new(RunnerErrorKind::Malformed(error.to_string()), &file)
            })?;
            let entry = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            Ok(Entry {
                name: format!("{folder}/{entry}"),
                input,
            })
        })
        .collect()
}

fn io_error(error: std::io::Error, path: &Path) -> RunnerError {
    RunnerError::new(RunnerErrorKind::Unreadable(error), path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::generate;

    #[test]
    fn t10_an_entry_is_read_back_as_its_input_set() {
        let root = std::env::temp_dir().join(format!("menura-corpus-{}", std::process::id()));
        let entry = root.join(CORPUS_FOLDER).join("security").join("seed-1-0");
        fs::create_dir_all(&entry).unwrap();
        let input = generate(1, 0);
        fs::write(
            entry.join(INPUT_FILE),
            serde_json::to_string(&input).unwrap(),
        )
        .unwrap();
        fs::write(
            root.join(CORPUS_FOLDER).join("security").join("README.md"),
            "x",
        )
        .unwrap();
        let found = entries(&root, "security").unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "security/seed-1-0");
        assert_eq!(found[0].input, input);
    }

    #[test]
    fn t10_a_missing_folder_has_no_entries() {
        assert!(
            entries(Path::new("no-such-directory"), "security")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn t10_the_repository_corpus_is_readable() {
        let conformance = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
        for folder in ["security", "policy-nodes", "determinism"] {
            assert!(
                conformance.join(CORPUS_FOLDER).join(folder).is_dir(),
                "{folder}"
            );
            entries(&conformance, folder).unwrap();
        }
    }
}
