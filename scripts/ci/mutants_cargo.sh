#!/usr/bin/env bash
# The cargo that `cargo mutants` calls (its CARGO), so that the test command of each mutant is the
# one T15 of spec/05-engineering-standards.md states: `cargo test` of the mutant's crate (the
# workspace's `.cargo/mutants.toml` sets `test_workspace = false`), then `just conformance`, run in
# the mutant's copy of the tree. Every other cargo command, `cargo test --no-run` included, runs
# unchanged.
#
# Usage: CARGO="$PWD/scripts/ci/mutants_cargo.sh" cargo-mutants mutants ...
# REAL_CARGO names the cargo to run; it defaults to the `cargo` of PATH.
set -euo pipefail

real_cargo="${REAL_CARGO:-cargo}"
if [ "${1:-}" != "test" ]; then
  exec "$real_cargo" "$@"
fi
for argument in "$@"; do
  if [ "$argument" = "--no-run" ]; then
    exec "$real_cargo" "$@"
  fi
done
"$real_cargo" "$@"
# The recipe of `just conformance` (justfile), so that the runner needs no `just`.
exec "$real_cargo" run --locked --quiet -p menura-conformance-runner -- conformance
