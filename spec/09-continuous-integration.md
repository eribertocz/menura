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
| `ossie-watch` | Daily at 05:23 UTC (CI-6.6) | Opens an `ossie-watch` issue for each Apache Ossie release or specification change (OSS-4.1) |
| `dependency-watch` | Daily at 06:47 UTC (CI-6.6) | Runs `cargo deny --locked check` on `main`. On failure it opens an issue labeled `impl` titled "Dependency check fails on main", with the failing advisories and yanked crates in its body; while such an issue is open, it adds a comment to it instead of opening another. It never changes code or `Cargo.lock` |
| `release-assets` | When a release is published, or dispatched by hand with a tag | Attaches every `spec/contracts/schemas/*.schema.json` of the release's tag as a release asset, replacing an asset of the same name, then fails if any schema of the tag is missing from the release (CON-0.3); from 1.0.0 also attaches the compatibility matrix (CI-4) |
| `release-distribution` | On the push of a tag `v<version>` whose version is `1.6.0-0` or later (CI-5.1) | Builds the command-line archives and the wheels of the tag, their bills of materials, the release sheet and the checksums file, signs every file with a Sigstore bundle, runs the platform's delivery check, and attaches them to the release of the tag (CI-5) |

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

From 1.6.0 every release carries an installable program that meets the platform's delivery
contract C6 1.0 (eribertocz/ornis, `spec/delivery/`, request issue #850), and the Python wheels,
with no package index. The `release-distribution` workflow does it from the tag, with the
repository's `GITHUB_TOKEN` and the workflow's own OIDC identity only: no secret and no setup by
the maintainer. The schemas and the compatibility matrix stay with `release-assets` (CON-0.3,
CI-4).

- **CI-5.1** **Trigger and scope.** `release-distribution` runs on the push of a tag `v*`, which GitHub sends when the maintainer creates the release and its tag; its signing identity is therefore the workflow, with trigger `push` and ref `refs/tags/v<version>` (C6 DLV-14.12). It does its work only for a tag whose version (the tag name without `v`) is `1.6.0-0` or later by SemVer precedence; for an earlier tag it ends without attaching anything. Every job builds from a checkout of the tag with `--locked`, the Rust toolchain and maturin pinned as in `python.yml`, and third-party actions and tools pinned by version and checksum. A build fails if the workspace version at the tag (`Cargo.toml`, `[workspace.package]`) is not the tag's version.
- **CI-5.2** **Platforms and archives.** One archive per platform of C6 DLV-2.2, built on a runner of that platform: `menura-<version>-linux-x86-64.tar.gz`, `menura-<version>-linux-arm64.tar.gz`, `menura-<version>-macos-x86-64.tar.gz`, `menura-<version>-macos-arm64.tar.gz` (gzip-compressed tar) and `menura-<version>-windows-x86-64.zip`. Each holds, at its root with no enclosing directory and nothing else: `menura` and `menura-mcp` built with `--release` (`.exe` on Windows, executable bit set elsewhere), the repository's `LICENSE`, and `NOTICES` (the third-party notices, a regular file with that exact name and no extension, C6 DLV-3.5), the license texts of every crate linked into the two programs, written by a pinned tool from `Cargo.lock`. The Linux programs are linked statically against musl, so they need nothing outside the archive on any system with glibc 2.34 or later, or none (DLV-2.3, DLV-2.4). Before packing, the job runs `menura --version` and fails unless it prints exactly the line `menura <version>` (ARC-5.11). The `semantic-compiler` alias (CON-0.5) is not distributed.
- **CI-5.3** **Bills of materials.** One CycloneDX JSON document (specification 1.5) per archive, `menura-<version>-<platform>.cdx.json`, of the crates linked into that archive's programs as resolved by `Cargo.lock` at the tag for that platform, without development dependencies. Its root component is Menura at `<version>`; each crate is a component with its version, its SPDX license expression and its package URL `pkg:cargo/<name>@<version>`, and the document states the dependency relations. It is written by a pinned tool, never by hand (DLV-4.5).
- **CI-5.4** **Wheels.** One wheel per platform of the `python-wheels` matrix (ARC-6.3), built and tested as that job does, keeping the file name maturin writes (`menura-<python version>-cp310-abi3-<platform tag>.whl`); a wheel whose name lacks `cp310-abi3` fails the job. Wheels are attached, checksummed and signed like the other files; they are not part of the C6 program.
- **CI-5.5** **Release sheet.** `menura-<version>-release.json`, valid against the release-sheet schema of C6 1.0 (DLV-5), with: `delivery_contract` `1.0`; `kind` `tool`; `programs` `menura` with role `main` and `menura-mcp` with role `mcp`; `commands.version` `["--version"]` and no `commands.serve`; `exit_codes` `0`, `1` and `2` as ARC-5.4 states; `configuration` `null`; `state` `[]`; `backup.method` `none`; `upgrade.migration` `none`, `upgrade.downgrade` `supported`, `upgrade.reads_state_from` a range starting at `<version>`, `configuration_changes` `[]`; `identity` `null`; `accepts` `[]`; `provides` the names of the Menura contracts of that version (`menura.query`, `menura.compiled_plan` and the others of `spec/contracts/README.md`); `resources` measured by compiling the smallest conformance case; `fixes_advisories` the advisories the version fixes (DLV-13). It is generated from the tag's files, never written by hand.
- **CI-5.6** **Checksums.** `menura-<version>-sha256sums.txt` lists every file this workflow attaches other than itself and the signature bundles: the archives, the bills of materials, the release sheet and the wheels. One line per file in the format of `sha256sum` (lowercase hexadecimal SHA-256, two spaces, the file name, a line feed), sorted by file name in byte order (DLV-4.1).
- **CI-5.7** **Signatures.** Every attached file, the checksums file included, gets a keyless Sigstore bundle with SLSA Provenance v1, recorded in the public transparency log and attached next to it as `<file>.sigstore.json` (DLV-4.2 to DLV-4.4). The signing job has only the permissions `id-token: write`, `contents: write` and `attestations: write`.
- **CI-5.8** **Delivery check.** Before attaching, the workflow runs the pinned `ornis-delivery check` (C6 DLV-14.8) on the files of the release; any finding fails the run and nothing is attached. The pinned version is the latest published `ornis` release when the version opens.
- **CI-5.9** **Order, attachment and failure.** The order is fixed: build (archives, wheels, bills of materials), release sheet, checksums, signatures, delivery check, attach. A job runs only when the jobs before it passed, so a failure on any platform attaches nothing. The attach job waits up to 30 minutes for the release of the tag to exist, then uploads each file, deleting first an asset of the same name, and finally downloads every file it attached and fails unless each matches the checksums file. Assets are never changed after a successful run (DLV-4.6): a correction is a new version. A failed run is repeated with GitHub's re-run of the same run, which keeps the `push` identity; runs for one tag never overlap (one concurrency group per tag, never cancelled).
- **CI-5.10** **No package index.** CI publishes to no package index: not PyPI, not crates.io, not any other registry. Publishing to PyPI needs an account set up by the maintainer, so it is out of scope until the maintainer decides it through a specification pull request.
- **CI-5.11** **Installation guide.** From 1.6.0 the repository has `docs/installation.md` (implementation scope), covering: downloading and unpacking the archive of the user's platform; installing the Python package with `pip install` of a release wheel; verifying a download with `sha256sum -c` against the checksums file (with the equivalent commands on macOS and Windows) and its Sigstore bundle; the Python versions the wheel accepts (ARC-6.3); and that the package is on no index (CI-5.10). It claims support only through the compatibility matrix (CI-4.4).

## CI-6 Shared runners

Every repository of the platform shares one pool of free GitHub runners, and a queue in one
repository delays all of them. These rules are Menura's form of the platform's runner rule
(DEP-4, adopted on the request issue #850). They never weaken a check (CI-3.1): they decide when
a job is needed, not what it checks.

- **CI-6.1** **Superseded runs.** Every workflow triggered by `pull_request` or `push` has a `concurrency` group keyed by the workflow and the pull request (the commit on `main`), with `cancel-in-progress: true`. A new push to a pull request cancels the runs of its earlier commits.
- **CI-6.2** **Text-only changes.** A pull request is a text-only change when every file it changes is a Markdown file (`*.md`), `spec/coverage-exempt.txt` or `spec/coverage-scope.txt`. No job that builds or tests the code reads these files. On a text-only change, the jobs `format`, `lint`, `unsafe`, `test`, `dependencies`, `dependency-graph`, `conformance`, `conformance-wrappers`, `conformance-clickhouse`, `platforms`, `agent-smoke`, `ossie-suites`, `stubs`, `benchmarks` and `python-wheels` skip their work; every other job runs. The decision is made inside the workflow from the files the pull request changes, never with a trigger path filter, and every check still reports under its own name, so the ruleset sees each required check (a job with a matrix reports each platform's name). A push to `main` runs every job, so the tag commit always has every result (CI-4.5).
- **CI-6.3** **Platform order.** A job on macOS or Windows starts only after the Linux job it repeats has passed on the same commit: `platforms` after `conformance-wrappers`, and the macOS and Windows `python-wheels` jobs after `python-wheels (linux-x86_64)`. On a pull request they run only when the change is not text-only (CI-6.2).
- **CI-6.4** **Caches and time limits.** A cache key contains the hash of the lock file it depends on (`Cargo.lock`) and the pinned toolchain, and only a push to `main` writes a cache. Every job sets `timeout-minutes`; the pull request that sets or changes a limit states the recent durations it is based on.
- **CI-6.5** **One push per round.** An implementation session pushes once per round of work: once when the pull request is ready for its first review, then once per round of review answers. It never pushes commit by commit (AGENTS.md section 5).
- **CI-6.6** **Staggered schedules.** The scheduled workflows start at the minutes CI-2 states, which no other module of the platform uses for its heaviest runs (DEP-4.3). A changed start time is reported on the request issue #850 the same day (WF-10.9).
- **CI-6.7** **Clean queue.** At every session start, and whenever the dependency board eribertocz/ornis#28 shows more than 20 runs waiting for Menura (DEP-4.4), the specification session cancels every queued or running run that can no longer be merged: a superseded commit, a pull request that is closed or merged, or a branch whose pull request is carried by another.
