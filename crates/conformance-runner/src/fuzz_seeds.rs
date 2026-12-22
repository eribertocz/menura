//! The seeds of the fuzz targets of T11, built from every conformance model and case that has
//! a target's documents: each seed is the target's documents in order, separated by one NUL
//! byte, and is named by the SHA-256 of its bytes.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::case_file::read_case;
use crate::error::{RunnerError, RunnerErrorKind};
use crate::fixture::{read_bytes, security_context_path};
use crate::runner::{area_folders, case_files, list_directory};

/// The seeds of every target: target name, then seed name to bytes.
pub type Seeds = BTreeMap<&'static str, BTreeMap<String, Vec<u8>>>;

/// The seeds of every target built from the conformance directory `conformance_directory`:
/// `model` from every model folder, `catalog` from those with a catalog state,
/// `security-context` from every context of every model, and `query-json` and `query-sql`
/// from every case with a security context and a query of the QRY-3 or the QRY-5 form.
///
/// # Errors
///
/// Returns a [`RunnerError`] when a model folder, a context or a case cannot be read.
pub fn build_seeds(conformance_directory: &Path) -> Result<Seeds, RunnerError> {
    let mut seeds = Seeds::new();
    for folder in list_directory(&conformance_directory.join("models"))? {
        let (model, schema) = (
            folder.join("model.yaml"),
            folder.join("catalog-schema.json"),
        );
        if !model.is_file() || !schema.is_file() {
            continue;
        }
        let base = [read_bytes(&model)?, read_bytes(&schema)?];
        add(&mut seeds, "model", &base);
        let state = folder.join("catalog-state.json");
        if state.is_file() {
            add(
                &mut seeds,
                "catalog",
                &[&base[..], &[read_bytes(&state)?]].concat(),
            );
        }
        let contexts = folder.join("contexts");
        if contexts.is_dir() {
            for context in list_directory(&contexts)? {
                let documents = [&base[..], &[read_bytes(&context)?]].concat();
                add(&mut seeds, "security-context", &documents);
            }
        }
    }
    for area in area_folders(&conformance_directory.join("cases"), None)? {
        for path in case_files(&area)? {
            add_case(&mut seeds, conformance_directory, &path)?;
        }
    }
    Ok(seeds)
}

/// Adds the query seed of the case at `path`, if it has a security context and a query.
fn add_case(
    seeds: &mut Seeds,
    conformance_directory: &Path,
    path: &Path,
) -> Result<(), RunnerError> {
    let case = read_case(path)?;
    let (Some(context), Some(query)) = (&case.security_context, &case.query) else {
        return Ok(());
    };
    let target = if query.get("sql").is_some() {
        "query-sql"
    } else {
        "query-json"
    };
    let folder = conformance_directory.join("models").join(&case.model);
    let documents = [
        read_bytes(&folder.join("model.yaml"))?,
        read_bytes(&folder.join("catalog-schema.json"))?,
        read_bytes(&security_context_path(&folder, context))?,
        query.to_string().into_bytes(),
    ];
    add(seeds, target, &documents);
    Ok(())
}

/// Adds the seed of `documents`, joined by NUL bytes, to `target`.
fn add(seeds: &mut Seeds, target: &'static str, documents: &[Vec<u8>]) {
    let bytes = documents.join(&0_u8);
    seeds
        .entry(target)
        .or_default()
        .insert(sha256_hex(&bytes), bytes);
}

/// The SHA-256 of `bytes` in lowercase hexadecimal, the name of a seed or a regression (T12).
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// `bytes` in lowercase hexadecimal.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Writes every seed to `<output>/<target>/<name>`, replacing what the target folders held.
///
/// # Errors
///
/// Returns a [`RunnerError`] when a folder or a file cannot be written.
pub fn write_seeds(seeds: &Seeds, output: &Path) -> Result<(), RunnerError> {
    let failed = |path: &Path| {
        let path = path.to_path_buf();
        move |error| RunnerError::new(RunnerErrorKind::Unreadable(error), &path)
    };
    for (target, files) in seeds {
        let folder = output.join(target);
        if folder.is_dir() {
            fs::remove_dir_all(&folder).map_err(failed(&folder))?;
        }
        fs::create_dir_all(&folder).map_err(failed(&folder))?;
        for (name, bytes) in files {
            let file = folder.join(name);
            fs::write(&file, bytes).map_err(failed(&file))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t11_seeds_cover_every_target_from_the_conformance_suite() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
        let seeds = build_seeds(&directory).unwrap();
        for target in [
            "model",
            "catalog",
            "security-context",
            "query-json",
            "query-sql",
        ] {
            assert!(
                seeds.get(target).is_some_and(|files| !files.is_empty()),
                "{target}"
            );
        }
        let model = seeds["model"].values().next().unwrap();
        assert_eq!(model.split(|byte| *byte == 0).count(), 2);
    }

    #[test]
    fn t12_a_seed_is_named_by_the_sha256_of_its_bytes() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
