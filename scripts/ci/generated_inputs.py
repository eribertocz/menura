"""Generated inputs (spec/09-continuous-integration.md CI-7.4, T11, T12, T6 to T9).

`fuzz <target> <seed>` runs one fuzz target (T11) with libFuzzer for its fixed number of runs,
from its seeds alone, with libFuzzer `-seed=<seed>`: it reproduces any run of the scheduled
workflow, and `just fuzz <target> <seed>` calls it. Its output is shown as libFuzzer writes it.

`scheduled [<seed>]` is the `generated-inputs` workflow: every fuzz target for its fixed number of
runs with the seed `YYYYMMDD` of the UTC date (or the seed given), then T6 and T7 (`properties`),
T8 (`determinism`) and the generated differential test of CS-4.7 (`properties --differential`, on
DuckDB and, when `CLICKHOUSE_URL` names a server, on ClickHouse) on 4,096 input sets from the same
seed (T9). The output of every tool is written to a file and never printed, because a finding can
be a vulnerability reported only privately (THR-5.3): each failure prints only the target or
property, the seed, the commit, the SHA-256 of the minimized input or the index of the input set
(and, for CS-4.7, the dialect), and the first error code or `abort`.

The differential run compares the rows of each dialect's plan with those of an oracle, the
reference evaluation of the query over the generated rows; it counts the queries the oracle
declines and reports them in its summary, and fails on any divergence. A divergence is reproduced
with `properties conformance --write <seed> <index> <directory>`, turned into a differential case
with an `oracle` file by an implementation session or the maintainer, and that case is classified
in `conformance/differential/divergences.yaml` as CS-4.8 says.

Every target runs with the limits of T12: 2,048 MiB of memory and 10 s per input.

Usage: python3 scripts/ci/generated_inputs.py fuzz <target> <seed>
       python3 scripts/ci/generated_inputs.py scheduled [<seed>]
Exit status: 0 when nothing fails, 1 on a failure, 2 on a usage error.
Requires the nightly toolchain FUZZ_TOOLCHAIN and cargo-fuzz (T17).
"""
import datetime
import hashlib
import os
import pathlib
import re
import subprocess
import sys
import tempfile

# T17: the nightly toolchain of fuzzing, pinned by date; the workflow installs the same one.
FUZZ_TOOLCHAIN = "nightly-2026-12-15"
# CI-7.4: the runs of each target, set so that each one takes about 10 minutes: 600 s at the
# rate of a 120 s run of seed 20261222 measured for #946 (model 129, catalog 211,
# security-context 203, query-json 100 and query-sql 196 inputs per second). The pull request that
# changes a value states the measured durations (CI-6.4).
RUNS = {
    "model": 75000,
    "catalog": 125000,
    "security-context": 120000,
    "query-json": 60000,
    "query-sql": 115000,
}
# T12: more than 2,048 MiB of memory or more than 10 s for one input is a failure.
LIMITS = ["-rss_limit_mb=2048", "-timeout=10"]
# T9, CI-7.4: the input sets of the scheduled run.
SCHEDULED_INPUT_SETS = 4096
SEEDS_FOLDER = pathlib.Path("target") / "fuzz-seeds"
REGRESSIONS_FOLDER = pathlib.Path("fuzz") / "regressions"
ARTIFACT_PREFIXES = ("crash-", "timeout-", "oom-", "leak-", "slow-unit-")
INTERNAL_MARK = "E_INTERNAL from `"
GENERATED_CASE = re.compile(r"case generated seed (\d+) input set (\d+):")
PROPERTY_FINDING = re.compile(r"^(T\d+) fails on (.*): (\S+): ")
DIFFERENTIAL_FINDING = re.compile(r"^CS-4\.7 seed \d+ (input set \d+ on \w+): (\S+): ")
# CS-4.7: the ClickHouse server of the differential run, when the workflow provides one.
CLICKHOUSE_URL_VARIABLE = "CLICKHOUSE_URL"


def date_seed(today=None):
    """The seed `YYYYMMDD` of a UTC date, today's by default (T9, CI-7.4)."""
    today = today or datetime.datetime.now(datetime.timezone.utc).date()
    return int(today.strftime("%Y%m%d"))


def fuzz_command(target, seed, work, artifacts):
    """The `cargo fuzz run` of one target: from its seeds alone (an empty working corpus first,
    then the seeds and the regressions), libFuzzer's `-seed` and `-runs` fixed (T11)."""
    return [
        "cargo", f"+{FUZZ_TOOLCHAIN}", "fuzz", "run", "--fuzz-dir", "fuzz",
        "--features", "libfuzzer", target,
        str(work), str(SEEDS_FOLDER / target), str(REGRESSIONS_FOLDER / target),
        "--", f"-seed={seed}", f"-runs={RUNS[target]}", *LIMITS,
        f"-artifact_prefix={artifacts}{os.sep}",
    ]


def first_error(log_text):
    """`E_INTERNAL` when the target reported a returned `E_INTERNAL`, `abort` otherwise (T12)."""
    return "E_INTERNAL" if INTERNAL_MARK in log_text else "abort"


def failing_input(artifacts):
    """The newest input libFuzzer wrote for a failure, preferring a minimized one, or None."""
    files = [path for path in pathlib.Path(artifacts).iterdir() if path.is_file()]
    minimized = [path for path in files if path.name.startswith("minimized-from-")]
    found = minimized or [path for path in files if path.name.startswith(ARTIFACT_PREFIXES)]
    return max(found, key=lambda path: (path.stat().st_mtime, path.name)) if found else None


def sha256_of(path):
    """The SHA-256 of a file in lowercase hexadecimal, the name of a regression (T12)."""
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()


def failure_line(subject, seed, commit, reference, code):
    """The only line printed for a failure (CI-7.4): never the input itself."""
    return f"generated-inputs: {subject} failed; seed {seed}; commit {commit}; {reference}; first error: {code}"


def property_failures(output, seed, commit):
    """The failure lines of the `properties` output: property, input set and first code."""
    lines = []
    for line in output.splitlines():
        match = PROPERTY_FINDING.match(line)
        if match:
            lines.append(failure_line(match.group(1), seed, commit, match.group(2), match.group(3)))
    return lines


def differential_failures(output, seed, commit):
    """The failure lines of the `properties --differential` output: input set, dialect and code."""
    lines = []
    for line in output.splitlines():
        match = DIFFERENTIAL_FINDING.match(line)
        if match:
            lines.append(failure_line("CS-4.7", seed, commit, match.group(1), match.group(2)))
    return lines


def differential_command(seed, count, clickhouse_url):
    """The `properties --differential` run of the scheduled workflow."""
    command = ["target/release/properties", "conformance", "--differential",
               "--seed", str(seed), "--count", count]
    if clickhouse_url:
        command += ["--clickhouse", clickhouse_url]
    return command


def determinism_failures(output, seed, commit):
    """The failure lines of the `determinism` output: one per generated input set that differs."""
    indices = sorted({int(match.group(2)) for match in GENERATED_CASE.finditer(output)})
    lines = [failure_line("T8", seed, commit, f"input set {index}", "differences") for index in indices]
    if not lines and "differences" in output and not re.search(r", 0 differences\s*$", output):
        lines.append(failure_line("T8", seed, commit, "a conformance case or corpus entry", "differences"))
    return lines


def run_quietly(command, log):
    """Runs `command` with its output written to `log` only; returns its exit status."""
    with open(log, "wb") as output:
        return subprocess.run(command, stdout=output, stderr=subprocess.STDOUT, check=False).returncode


def build_tools():
    """Builds the property tools the scheduled run uses, in release."""
    subprocess.run(
        ["cargo", "build", "--locked", "--quiet", "--release", "-p", "menura-conformance-runner",
         "--bin", "properties", "--bin", "determinism"],
        check=True, stdout=subprocess.DEVNULL,
    )


def build_seeds():
    """Writes the seeds of every target from the conformance suite (T11)."""
    subprocess.run(
        ["cargo", "run", "--locked", "--quiet", "--release", "-p", "menura-conformance-runner",
         "--bin", "fuzz-seeds", "--", "conformance", str(SEEDS_FOLDER)],
        check=True, stdout=subprocess.DEVNULL,
    )
    for target in RUNS:
        (REGRESSIONS_FOLDER / target).mkdir(parents=True, exist_ok=True)


def fuzz_target(target, seed, commit, scratch):
    """Runs one target quietly; returns its failure line, or None."""
    work, artifacts = scratch / target / "work", scratch / target / "artifacts"
    work.mkdir(parents=True)
    artifacts.mkdir(parents=True)
    log = scratch / target / "fuzz.log"
    if run_quietly(fuzz_command(target, seed, work, artifacts), log) == 0:
        return None
    code = first_error(log.read_text(errors="replace"))
    found = failing_input(artifacts)
    if found is not None:
        minimize = ["cargo", f"+{FUZZ_TOOLCHAIN}", "fuzz", "tmin", "--fuzz-dir", "fuzz",
                    "--features", "libfuzzer", target, str(found), "--", *LIMITS,
                    f"-artifact_prefix={artifacts}{os.sep}"]
        run_quietly(minimize, scratch / target / "tmin.log")
        found = failing_input(artifacts)
    reference = f"input sha256 {sha256_of(found)}" if found else "no input written"
    return failure_line(f"fuzz target {target}", seed, commit, reference, code)


def run_tool(command, scratch, name):
    """Runs a property tool quietly; returns its exit status and output."""
    log = scratch / f"{name}.log"
    status = run_quietly(command, log)
    return status, log.read_text(errors="replace")


def scheduled(seed, commit):
    """The `generated-inputs` workflow (CI-7.4); returns every failure line."""
    build_tools()
    build_seeds()
    failures = []
    with tempfile.TemporaryDirectory() as directory:
        scratch = pathlib.Path(directory)
        for target in RUNS:
            line = fuzz_target(target, seed, commit, scratch)
            if line:
                failures.append(line)
        count = str(SCHEDULED_INPUT_SETS)
        status, output = run_tool(
            ["target/release/properties", "conformance", "--seed", str(seed), "--count", count],
            scratch, "properties")
        found = property_failures(output, seed, commit)
        if status != 0 and not found:
            found = [failure_line("T6, T7", seed, commit, "the property run", "abort")]
        failures.extend(found)
        status, output = run_tool(
            ["target/release/determinism", "conformance", "--work", str(scratch / "determinism"),
             "--seed", str(seed), "--count", count],
            scratch, "determinism")
        found = determinism_failures(output, seed, commit) if status != 0 else []
        if status != 0 and not found:
            found = [failure_line("T8", seed, commit, "the determinism run", "abort")]
        failures.extend(found)
        status, output = run_tool(
            differential_command(seed, count, os.environ.get(CLICKHOUSE_URL_VARIABLE)),
            scratch, "differential")
        found = differential_failures(output, seed, commit)
        if status != 0 and not found:
            found = [failure_line("CS-4.7", seed, commit, "the differential run", "abort")]
        failures.extend(found)
    return failures


def main(arguments):
    if len(arguments) == 3 and arguments[0] == "fuzz" and arguments[1] in RUNS:
        build_seeds()
        work = pathlib.Path("target") / "fuzz-work" / arguments[1]
        artifacts = pathlib.Path("target") / "fuzz-artifacts" / arguments[1]
        for folder in (work, artifacts):
            folder.mkdir(parents=True, exist_ok=True)
        for stale in work.iterdir():
            stale.unlink()
        return subprocess.run(fuzz_command(arguments[1], int(arguments[2]), work, artifacts), check=False).returncode
    if arguments[:1] == ["scheduled"] and len(arguments) <= 2:
        seed = int(arguments[1]) if len(arguments) == 2 else date_seed()
        commit = os.environ.get("GITHUB_SHA") or subprocess.run(
            ["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
        failures = scheduled(seed, commit)
        for line in failures:
            print(line)
        print(f"generated-inputs: seed {seed}, commit {commit}: {len(failures)} failures")
        return 1 if failures else 0
    print(__doc__.split("Usage: ")[1].split("\n\n")[0], file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
