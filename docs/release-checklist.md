# Release checklist

The steps of a Menura release, in order. The maintainer creates the release; the workflows do
everything that can be automated (CI-2, CI-5). A release is never changed after it is published:
a correction is a new version (C6 DLV-4.6).

## Before the tag (one pull request, on an `issue-` branch)

1. **Version.** Set `version` in `[workspace.package]` of `Cargo.toml` to the new version and run
   `cargo build` once to update the workspace crates in `Cargo.lock`; no other crate may change. The release fails when the tag's version is not this one (CI-5.1).
2. **Changelog.** Write the version's section of `CHANGELOG.md` from the commits since the last
   tag:

   ```sh
   python3 -I scripts/release/changelog.py "<version> - <date>" v<previous version> HEAD --prepend CHANGELOG.md
   ```

   Read the result, keep its order, and under `### Security` write one line per advisory the
   version fixes, as `- Fixes GHSA-xxxx-xxxx-xxxx: <summary>`: the release sheet lists them in
   `fixes_advisories` (CI-5.5, C6 DLV-13.3).
3. **Benchmark baseline (R7).** Refresh `benchmarks/baseline.json` with the instruction counts of
   the release commit, so the next version is measured against this one:

   ```sh
   cargo build --locked --release -p menura-benchmarks
   target/release/menura-benchmarks write-baseline benchmarks/baseline.json
   ```

   The pull request names the cause, as R7 requires: "baseline of release <version>".
4. **Toolchain.** If the Rust toolchain changes, change `rust-toolchain.toml`, `rust-version` in
   `Cargo.toml` and every `RUST_TOOLCHAIN` of `.github/workflows/` together; the release scripts'
   tests fail when they differ.
5. **DuckDB.** If `libduckdb-sys` changes in `Cargo.lock`, pin the new release URL and the SHA-256
   of its archive in `scripts/ci/fetch_duckdb.py` (D.06); the CI jobs refuse any other archive.
6. **Delivery check.** Pin in `.github/workflows/release-distribution.yml` the latest `ornis`
   release that knows the declared C6 version (`ORNIS_VERSION`) and the SHA-256 of its
   `linux-x86-64` archive (`ORNIS_ARCHIVE_SHA256`) (CI-5.8, C6 DLV-14.8).
7. **Checks.** Every check of `AGENTS.md` section 5 passes on the pull request, and
   `cargo deny --locked check` passes on `main` after it merges.

## The tag

8. Create the GitHub release with its tag `v<version>` on the merged commit of `main`. Pushing the
   tag starts `release-distribution` (CI-5.1); publishing the release starts `release-assets`
   (schemas and compatibility matrix, CON-0.3, CI-4).

## After the tag

9. **Distribution.** `release-distribution` passes: the five archives, their bills of materials,
   the wheels, the release sheet and the checksums file are attached, each with its
   `.sigstore.json` bundle (CI-5). If a job failed, fix the cause in a new version, or use
   GitHub's re-run of the same run for a transient failure: never a new run by hand (CI-5.9).
10. **Assets.** `release-assets` passes: every contract schema and the compatibility matrix are
    attached (CON-0.3, CI-4).
11. **Verify as a user.** On one machine, follow [`installation.md`](installation.md): download an
    archive and the checksums file, verify both, and run `menura --version`.
12. **Dependencies.** Run `cargo deny --locked check` on a checkout of the tag, and write any
    advisory it reports in a new issue labeled `impl`.
