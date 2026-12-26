//! `fuzz-seeds <conformance-directory> <output-directory>`: writes the seeds of every fuzz
//! target (T11), built from the conformance models and cases, to
//! `<output-directory>/<target>/<sha256>`. `just fuzz` and the `properties` job run it before
//! fuzzing or replaying (T12).

#![forbid(unsafe_code)]
#![allow(
    clippy::disallowed_methods,
    reason = "A2: like the command-line wrapper, the seed builder reads its arguments"
)]
#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "Q2: the panic lints bind the library crates; this crate is test tooling, never \
              shipped, whose failures stop a check run"
)]

use std::path::Path;
use std::process::ExitCode;

use menura_conformance_runner::fuzz_seeds::{build_seeds, write_seeds};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [conformance, output] = arguments.as_slice() else {
        eprintln!("usage: fuzz-seeds <conformance-directory> <output-directory>");
        return ExitCode::from(2);
    };
    let written = build_seeds(Path::new(conformance))
        .and_then(|seeds| write_seeds(&seeds, Path::new(output)).map(|()| seeds));
    match written {
        Ok(seeds) => {
            for (target, files) in &seeds {
                println!("{target}: {} seeds", files.len());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("fuzz-seeds: {error}");
            ExitCode::from(2)
        }
    }
}
