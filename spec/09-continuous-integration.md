# 9. Continuous integration

Every check that CI runs, with its trigger, the rule it enforces and whether it blocks. CI runs on
GitHub Actions (WF-8.0). Blocking checks are required by branch protection.

## CI-1 On every pull request and every push to `main`

| Check name | Command or mechanism | Enforces | Blocks |
|---|---|---|---|
| `format` | `cargo fmt --check` | Q3 | Yes |
| `lint` | `cargo clippy --all-targets -- -D warnings` with `pedantic`, `unwrap_used`, `expect_used`, `panic`, `missing_docs` denied | Q2, Q3, Q4, Q7 | Yes |
| `unsafe` | Every crate root has `#![forbid(unsafe_code)]` | Q1 | Yes |
| `test` | `cargo test --all-targets` | T2, T5 | Yes |
| `dependencies` | `cargo deny check` (allowlist, banned I/O crates, licenses) | A1, A2 | Yes |
| `dependency-graph` | Workspace graph test: direction of chapter 5.2, no cycles, wrappers depend only on `core` | S6–S8, A4 | Yes |
| `conformance` | `just conformance` with non-default DuckDB settings | T1–T4, E6-5.4 | Yes |
| `conformance-wrappers` | The suite run through the Python package, the CLI and the MCP server, results identical to `core` (ARC-6.9) | A4 | Yes |
| `conformance-clickhouse` | From 1.1.0: every `plan` and `runtime_error` case run with `dialect: clickhouse` on the pinned ClickHouse release, with the E6-7.8 settings reversed at session level and a server time zone that is not UTC (E6-7.10, CS-2.3a) | T3, E6-7.10 | Yes |
| `platforms` | On macOS arm64, macOS x86_64 and Windows x86_64: build and test the crates `core`, `cli` and `mcp`; compile every conformance case with `core` and compare each output with its golden file as CS-2.3 and CS-2.10 state, without executing SQL and with no pending case; prove that every CLI and MCP output equals the `core` output for the same call (ARC-6.9); and check that the SHA-256 of every CLI output equals the one the `conformance-wrappers` job computes on Linux x86_64 for the same call (PLT-1.2) | PLT-1 | Yes |
| `agent-smoke` | From 0.9.0: one scripted client that uses only `menura-mcp` (discover with `describe`, `compile`, a typed error, a refused metric), against a deterministic stub; never blocks a release (7.1) | ARC-6.7 | No |
| `ossie-suites` | Apache Ossie suites at the tracked commit against `expected-failures.yaml` | OSS-2.3, OSS-2.4 | Layer 3 from 0.7.0; Layer 2 never until it blocks (OSS-2.3) |
| `rule-coverage` | Every behavioral rule ID of the coverage scope (CS-2.6) is cited by a case, and every process rule ID of the scope by a CI check or review item; the rest is reported | T1, CS-2.6 | Yes |
| `contracts` | Each contract schema is valid; a changed schema has a bumped version and updated examples | A3, A5 | Yes |
| `examples` | `python3 scripts/check_examples.py` | Contracts chapter | Yes |
| `index` | `python3 scripts/build_index.py --check` | Index | Yes |
| `stubs` | End-to-end tests with stub modules that only speak the contracts | A6 | Yes |
| `benchmarks` | Benchmarks of R1–R3; a regression above 10 % fails | R1–R3 | Yes |
| `scope` | Branch name prefix vs files changed (`spec/` inside the specification scope only, `issue-` outside it only) | WF-6.3 | Yes |
| `co-author` | Every commit has a `Co-Authored-By` trailer | WF-6.4 | Yes |
| `issue-label` | The linked issue carries exactly one of `spec` or `impl` | WF-6.5 | Yes |
| `language` | Non-English titles, bodies and commit subjects | WF-9.3 | No (warning) |

**Agent smoke test.** From 0.9.0, the `agent-smoke` job runs a fixed client script, with no language model, against `menura-mcp` over standard input and output, on a conformance model: `initialize` and `tools/list`; `describe`; `compile` of a valid query (a plan); `compile` with a misspelled metric (`E_NAME_NOT_FOUND` with `alternatives`, PLN-5.4); and `compile` of a metric the context may not use (the same error as a missing metric, PLN-5.4a). It uses only public interfaces, and its result never blocks a release (7.1).

## CI-2 Scheduled

| Check name | Schedule | Action |
|---|---|---|
| `ossie-watch` | Daily | Opens an `ossie-watch` issue for each Apache Ossie release or specification change (OSS-4.1) |
| `dependency-watch` | Daily | Runs `cargo deny --locked check` on `main`. On failure it opens an issue labeled `impl` titled "Dependency check fails on main", with the failing advisories and yanked crates in its body; while such an issue is open, it adds a comment to it instead of opening another. It never changes code or `Cargo.lock` |
| `release-assets` | When a release is published, or dispatched by hand with a tag | Attaches every `spec/contracts/schemas/*.schema.json` of the release's tag as a release asset, replacing an asset of the same name, then fails if any schema of the tag is missing from the release (CON-0.3); from 1.0.0 also attaches the compatibility matrix (CI-4); from 1.6.0 the same run also distributes the release (CI-5) |
| `release-wheels` | In each run of `release-assets`, from 1.6.0 (CI-5.1) | On each platform of the `python-wheels` matrix, builds the `abi3` wheel of the tag, installs it and runs the package tests as `python-wheels` does, and keeps the wheel for `release-checksums`; attaches nothing (CI-5.2) |
| `release-cli` | In each run of `release-assets`, from 1.6.0 (CI-5.1) | On each platform of CI-5.2, builds the `menura` binary of the tag and packs it into its archive; attaches nothing (CI-5.2) |
| `release-sbom` | In each run of `release-assets`, from 1.6.0 (CI-5.1) | Writes the CycloneDX SBOM of the Rust dependency graph of the tag; attaches nothing (CI-5.2) |
| `release-checksums` | After `release-assets`, `release-wheels`, `release-cli` and `release-sbom` pass | Writes `SHA256SUMS` over every asset the release will hold (CI-5.3) |
| `release-attest` | After `release-checksums` passes | Creates a signed build provenance attestation for every file of `SHA256SUMS` and for `SHA256SUMS` itself (CI-5.4) |
| `release-attach` | After `release-attest` passes | Attaches the files of `release-wheels`, `release-cli`, `release-sbom` and `release-checksums`, then checks the release against `SHA256SUMS` (CI-5.5) |

## CI-3 Rules

- **CI-3.1** A check is added, removed or weakened only through a specification pull request (section 6.8).
- **CI-3.2** Workflow files live in `.github/workflows/` and are owned by the maintainer (CODEOWNERS).

## CI-4 Compatibility matrix

From 1.0.0 every release publishes a compatibility matrix (roadmap 7.1, row 1.0.0). It states only what CI verified on the release's tag commit, never a universal claim.

- **CI-4.1** **Assets.** The `release-assets` workflow attaches `compatibility-matrix.json` and `compatibility-matrix.md` to the release. It generates both from the results of the CI runs of the tag commit; neither is written by hand. The Markdown file is a table rendering of the JSON file and adds nothing.
- **CI-4.2** **Rows.** One row per channel and platform that CI built and tested on the tag commit: `core` (the Rust crate's public functions), `cli` (the `menura` binary) and `mcp` (the `menura-mcp` binary) on the platform of the `conformance` and `conformance-wrappers` jobs, and `python` once per wheel platform of ARC-6.3 whose `python-wheels` job installed the wheel and ran the package tests. They also appear, for `core`, `cli` and `mcp`, once per platform of the `platforms` job that passed (PLT-1.1). These rows are for the dialect `duckdb`. For a tag whose version is 1.1.0 or later by SemVer precedence (so a pre-release of 1.1.0 is earlier), `core` also has a row for the dialect `clickhouse` on the platform of the `conformance-clickhouse` job (E6-7.10); an earlier tag has no such row and does not depend on that job. A channel, platform or dialect that no job tested has no row.
- **CI-4.3** **Columns.** Each row carries the Menura version and the commit; the channel and the platform (operating system and architecture); the dialect and the exact engine version the suite ran on (the DuckDB version, or the ClickHouse server version with the version of its time-zone data, E6-7.16, EXE-6.1); the Apache Ossie normative version and tracked commit of the capability profile (DSC-4); the conformance cases passed and in total; the Apache Ossie suite outcomes as passed, expected failures and unexpected results (OSS-2.4), or `null` on a row whose dialect the `ossie-suites` job does not run (the suites run on DuckDB only), never the outcomes of another dialect; for `cli`, `mcp` and `python`, whether `conformance-wrappers` (or, on a wheel platform without it, the package tests) passed; on a row of the `platforms` job, the engine version and the Apache Ossie suite outcomes are `null`, because no SQL runs there, the conformance counts are those of that job's own compile-only run, and the wrapper column states whether that job passed; and the URL of each CI run it reports.
- **CI-4.4** **Claims.** Support is claimed only for the rows of the matrix. Documentation and release notes cite the matrix instead of restating platforms or versions, and a combination it does not list is unverified, not supported.
- **CI-4.5** **Failure.** The workflow fails, and attaches no matrix, if any job a row depends on did not pass on the tag commit or did not run on it.

## CI-5 Release distribution

From 1.6.0 every release carries what a user needs to install Menura and to check what they
installed, with no package index (roadmap 7.2, row 1.6.0). The `release-assets` workflow does it
in the same run that attaches the schemas (CON-0.3) and the compatibility matrix (CI-4), from the
release's tag, with the repository's `GITHUB_TOKEN` and the workflow's own OIDC identity only: no
secret and no setup by the maintainer.

- **CI-5.1** **Scope.** The jobs of CI-5 run for a tag whose version (the tag name without its leading `v`) is `1.6.0-0` or later by SemVer precedence, so a pre-release of 1.6.0 gets them too; for an earlier tag they are skipped and the run is the one CI-2 describes for `release-assets`. Every job builds from a checkout of the tag with `--locked`, the Rust toolchain and maturin versions pinned as in `python.yml`, and the third-party actions pinned by commit. A build job fails if the workspace version at the tag (`Cargo.toml`, `[workspace.package]`) is not the tag's version.
- **CI-5.2** **Assets.** Besides the schemas and the compatibility matrix, each run attaches these assets, where `<version>` is the tag's version:
  - **Wheels.** One wheel per platform of the `python-wheels` matrix of `python.yml` (ARC-6.3): Linux x86_64 and aarch64, macOS x86_64 and arm64, Windows x86_64, each built and tested on that platform's runner of that matrix. Each keeps the file name maturin writes, `menura-<python version>-cp310-abi3-<platform tag>.whl`, where `<python version>` is `<version>` in its PEP 440 form; a wheel whose name does not contain `cp310-abi3` fails the job.
  - **Command-line binaries.** One archive per platform, built on the runner of the same platform in that matrix: `menura-<version>-linux-x86_64.tar.gz`, `menura-<version>-linux-aarch64.tar.gz`, `menura-<version>-macos-x86_64.tar.gz` and `menura-<version>-macos-arm64.tar.gz` (gzip-compressed tar), and `menura-<version>-windows-x86_64.zip`. Each holds, at its root and nothing else, the `menura` binary of the crate `menura-cli` built with `--release`, with its executable bit set (`menura.exe` on Windows) and the repository's `LICENSE`. Before packing, the job runs the binary with `--version` and fails unless it prints `<version>`. The `semantic-compiler` alias (CON-0.5) and `menura-mcp` are not distributed.
  - **SBOM.** `menura-<version>.cdx.json`: a CycloneDX JSON document (specification version 1.5 or later) of the Rust dependency graph of the crates `menura-cli` and `python`, as resolved by `Cargo.lock` at the tag, with normal and build dependencies and without development dependencies. Its root component is Menura at `<version>`; each crate is a component with its name, version, package URL (`pkg:cargo/<name>@<version>`) and declared license, and the document states the dependency relations between them. It is written by a pinned tool, never by hand.
  - **Checksums.** `SHA256SUMS` (CI-5.3).
- **CI-5.3** **Checksums.** `SHA256SUMS` lists every asset of the release other than itself: the wheels, the archives and the SBOM of this run, and every other asset the release holds when `release-checksums` runs (the schemas and the compatibility matrix, and any asset attached by hand), read back from the release. It has one line per asset in the format of `sha256sum`: the lowercase hexadecimal SHA-256 of the file, two spaces and the asset name, ending with a line feed; lines are sorted by asset name in byte order. An asset of the kinds of CI-5.2 left on the release by an earlier run is not listed: `release-attach` replaces or removes it.
- **CI-5.4** **Provenance.** `release-attest` signs build provenance for every file listed in `SHA256SUMS` and for `SHA256SUMS` itself with GitHub artifact attestations (the action `actions/attest-build-provenance`), using only the permissions `id-token: write` and `attestations: write`. Each attestation names the run, the workflow and the tag commit, so that `gh attestation verify <file> --repo eribertocz/menura` succeeds for every asset of the release. The attestations are stored by GitHub, not attached as assets.
- **CI-5.5** **Order and attachment.** For the assets of CI-5.2 the order is fixed: build (`release-wheels`, `release-cli`, `release-sbom`, each keeping its files as workflow artifacts and attaching nothing), checksum (`release-checksums`, after `release-assets` has attached the schemas and the matrix), attest (`release-attest`), attach (`release-attach`). `release-attach` uploads each file, deleting first an asset of the same name; deletes every asset of the kinds of CI-5.2 (`menura-*.whl`, `menura-*-*.tar.gz`, `menura-*-*.zip`, `menura-*.cdx.json`) that this run did not produce; then downloads every asset of the release and fails unless every asset other than `SHA256SUMS` is listed in `SHA256SUMS` and every listed asset is on the release with that SHA-256.
- **CI-5.6** **Failure.** The workflow fails if any job of CI-5 fails or does not run for a tag in scope. A job runs only when the jobs before it in CI-5.5 passed: if a build fails on any platform, or `release-assets` fails (a missing schema, CON-0.3, or CI-4.5), no file of CI-5.2 is checksummed, attested or attached by that run, and the release keeps the assets it had before. Only a failure inside `release-attach` can leave the release partly updated; its final check then fails and names each mismatching asset.
- **CI-5.7** **Re-run.** Dispatching `release-assets` by hand with the tag (`workflow_dispatch`, input `tag`) runs CI-5 again for that tag and is idempotent: it attaches the same set of asset names, replaces each asset of CI-5.2, removes stale ones (CI-5.5) and rewrites `SHA256SUMS`, so that after a successful run `SHA256SUMS` and the newest attestations describe exactly the bytes on the release. The builds need not be byte-for-byte reproducible; attestations of earlier runs stay in GitHub's store and do not affect verification. Runs for the same tag never overlap (one concurrency group per tag, never cancelled).
- **CI-5.8** **No package index.** CI publishes to no package index: not PyPI, not crates.io, not any other registry. Publishing to PyPI needs an account set up by the maintainer, so it is out of scope until the maintainer decides it, through a specification pull request. Until then the Python package is installed with `pip install` of the wheel's release URL or of the downloaded file.
- **CI-5.9** **Installation guide.** From 1.6.0 the repository has a user guide, `docs/installation.md` (implementation scope), that covers: installing the Python package with `pip install` of a release wheel, by URL or from a downloaded file, choosing the wheel of the user's platform; downloading and unpacking a command-line binary; verifying a download with `sha256sum -c SHA256SUMS` (with the equivalent commands on macOS and Windows) and with `gh attestation verify <file> --repo eribertocz/menura`; the Python versions the wheel accepts (GIL-enabled CPython 3.10 and later, the `requires-python` of the package and its `abi3` tag, ARC-6.3); and the platforms for which a wheel and a binary are attached. It states that the package is not on PyPI (CI-5.8). It lists which assets exist for which platform but claims support only through the compatibility matrix (CI-4.4), which it cites.
