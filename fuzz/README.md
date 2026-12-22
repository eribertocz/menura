# Fuzz targets (T11)

Test tooling, outside the workspace and never shipped: one `cargo-fuzz` target per input
contract, each calling only the public functions of `menura-core` (`src/lib.rs`).

| Target | Documents, separated by one NUL byte | Functions |
|---|---|---|
| `model` | model, catalog schema | `load`, `validate` |
| `catalog` | model, catalog schema, catalog state | `load`, `with_state` |
| `security-context` | model, catalog schema, security context | `describe` |
| `query-json` | model, catalog schema, security context, query (QRY-3) | `compile` |
| `query-sql` | model, catalog schema, security context, query (QRY-5) | `compile` |

An input fails when the process aborts or when a returned document carries `E_INTERNAL` (T12).

- `just fuzz <target> <seed>` runs a target from its seeds alone, with libFuzzer `-seed` and the
  fixed `-runs` of the scheduled `generated-inputs` workflow, so it reproduces any of its runs. It
  needs the nightly toolchain and the `cargo-fuzz` version pinned in
  `scripts/ci/generated_inputs.py` and `.github/workflows/generated-inputs.yml` (T17).
- `just fuzz-replay` runs every target's function once over its seeds and regressions on the
  stable toolchain, as the `properties` job does (CI-7.1).

The seeds are built from the conformance suite by `fuzz-seeds` (`target/fuzz-seeds/<target>/`).
A failing input, minimized, becomes `regressions/<target>/<sha256 of the input>` in the pull
request that fixes it, with a conformance case for the rule the fix concerns (T12).
