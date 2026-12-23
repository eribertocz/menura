//! `replay <target> <directory>...`: runs the function of a fuzz target once over every file
//! of the directories, its seeds and regressions, on the stable toolchain and without
//! libFuzzer (T12, CI-7.1). Prints each failing file by name and exits `1` on any failure; a
//! panic or a stack overflow ends the process, which also fails.

#![forbid(unsafe_code)]
#![allow(
    clippy::disallowed_methods,
    reason = "A2 does not apply to test tooling: like the conformance runner, the replay reads \
              its arguments and the seed and regression files"
)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use menura_fuzz::{Target, run};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((name, directories)) = arguments.split_first() else {
        eprintln!("usage: replay <target> <directory>...");
        return ExitCode::from(2);
    };
    let Some(target) = Target::parse(name) else {
        eprintln!("replay: unknown target `{name}`");
        return ExitCode::from(2);
    };
    let mut files = Vec::new();
    for directory in directories {
        match files_of(Path::new(directory)) {
            Ok(found) => files.extend(found),
            Err(error) => {
                eprintln!("replay: `{directory}`: {error}");
                return ExitCode::from(2);
            }
        }
    }
    let mut failures = 0_usize;
    for file in &files {
        let data = match std::fs::read(file) {
            Ok(data) => data,
            Err(error) => {
                eprintln!("replay: `{}`: {error}", file.display());
                return ExitCode::from(2);
            }
        };
        if let Err(failure) = run(target, &data) {
            println!("{name}: `{}`: {failure}", file.display());
            failures += 1;
        }
    }
    println!(
        "{name}: {} inputs replayed, {failures} failures",
        files.len()
    );
    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The files of `directory` in name order, none when it does not exist.
fn files_of(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()?;
    files.retain(|path| path.is_file());
    files.sort();
    Ok(files)
}
