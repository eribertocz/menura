"""Mutation check (spec/09-continuous-integration.md CI-7.3 `mutants` and CI-7.5 `mutants-full`,
rules T15 and T16 of spec/05-engineering-standards.md).

Reads `outcomes.json`, which `cargo mutants` writes in its output directory. A mutant is in the
mutation scope when its file is in the security scope (`security_scope.py`).

- `diff`: the run of a pull request over the code it changes (`cargo mutants --in-diff`). It fails
  on a missed mutant in the mutation scope and reports the missed mutants elsewhere (CI-7.3). A run
  that tested no mutant passes.
- `full`: the scheduled run over the whole mutation scope (CI-7.5). Its score is the caught and
  timed-out mutants over the caught, timed-out and missed ones, unviable mutants excluded, in
  percent truncated to one decimal (T15). It fails when the score is below the `mutation` floor of
  `quality-floors.json`, and then writes the body of the issue CI-7.5 opens to `<report>`.
- `score`: prints the score of a full run, as `measure` of `check_coverage.py` does for coverage.

A run whose baseline failed has no mutant results, and fails every mode.

The functions that decide return their findings as data, a `Verdict`; only `main` writes them to
standard output and writes the report.

Usage:
  python3 scripts/ci/check_mutants.py diff <outcomes.json>
  python3 scripts/ci/check_mutants.py full <outcomes.json> <floors.json> <report.md> [<run-url>]
  python3 scripts/ci/check_mutants.py score <outcomes.json>
The current directory is the repository root.
Exit status: 0 when the rule holds, 1 on a failure or an unreadable input.
"""
import dataclasses
import decimal
import enum
import json
import pathlib
import sys

# A sibling script: `python3 -I` does not put this folder on the module path.
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import security_scope  # noqa: E402

MUTATION = "mutation"
CAUGHT = "CaughtMutant"
MISSED = "MissedMutant"
TIMEOUT = "Timeout"
UNVIABLE = "Unviable"
BASELINE = "Baseline"
SUCCESS = "Success"
FULL = 1000


class Level(enum.Enum):
    """The level of a GitHub Actions annotation."""

    ERROR = "error"
    WARNING = "warning"


@dataclasses.dataclass(frozen=True)
class Annotation:
    """A GitHub Actions annotation: shown on the run with its level and title."""

    level: Level
    title: str
    message: str

    def render(self):
        """The workflow command line that shows the annotation."""
        return f"::{self.level.value} title={self.title}::{self.message}"


@dataclasses.dataclass(frozen=True)
class Note:
    """A plain line of the log."""

    text: str

    def render(self):
        """The line as written."""
        return self.text


@dataclasses.dataclass(frozen=True)
class Verdict:
    """What a mode decided: its exit status, its findings in output order, and for a failing
    `full` run the body of the CI-7.5 issue."""

    status: int
    findings: tuple
    report: str | None = None


class MutantsError(Exception):
    """An input of the check cannot be read, or the baseline failed."""


class Mutant:
    """One tested mutant: where it is, what it changes, and its outcome."""

    def __init__(self, description, file, outcome):
        self.description = description
        self.file = file
        self.outcome = outcome


def describe(mutant):
    """The one-line description `cargo mutants` prints for a mutant."""
    span = mutant.get("span", {}).get("start", {})
    function = mutant.get("function") or {}
    name = function.get("function_name") if isinstance(function, dict) else None
    where = f"{mutant.get('file')}:{span.get('line', '?')}:{span.get('column', '?')}"
    action = mutant.get("name") or f"replace with {mutant.get('replacement')}"
    return f"{where}: {action}" + (f" in {name}" if name and name not in action else "")


def read_outcomes(text):
    """The mutants of an `outcomes.json`; a failed or missing baseline is an error."""
    try:
        document = json.loads(text)
        outcomes = document["outcomes"]
    except (json.JSONDecodeError, KeyError, TypeError) as error:
        raise MutantsError(f"outcomes.json cannot be read: {error}") from error
    mutants = []
    for outcome in outcomes:
        scenario = outcome.get("scenario")
        if scenario == BASELINE:
            if outcome.get("summary") != SUCCESS:
                raise MutantsError("the baseline build or tests failed, so no mutant was judged")
            continue
        mutant = scenario.get("Mutant") if isinstance(scenario, dict) else None
        if not isinstance(mutant, dict):
            raise MutantsError(f"an outcome has an unknown scenario: {scenario!r}")
        mutants.append(Mutant(describe(mutant), mutant.get("file"), outcome.get("summary")))
    return mutants


def missed(mutants, scope, in_scope):
    """The descriptions of the missed mutants whose file is (or is not) in `scope`, sorted."""
    return sorted(m.description for m in mutants if m.outcome == MISSED and (m.file in scope) == in_scope)


def score_tenths(mutants, scope):
    """The score of the mutants of `scope` in tenths of a percent, truncated (T15); 1,000 when
    none was caught, timed out or missed."""
    judged = [m for m in mutants if m.file in scope and m.outcome in (CAUGHT, TIMEOUT, MISSED)]
    if not judged:
        return FULL
    detected = sum(1 for m in judged if m.outcome != MISSED)
    return detected * FULL // len(judged)


def read_floor(text):
    """The `mutation` floor of `quality-floors.json` in tenths."""
    try:
        document = json.loads(text, parse_float=decimal.Decimal)
        scaled = decimal.Decimal(document[MUTATION]) * 10
    except (json.JSONDecodeError, KeyError, TypeError, decimal.InvalidOperation) as error:
        raise MutantsError(f"quality-floors.json has no readable `{MUTATION}` floor: {error}") from error
    if scaled != scaled.to_integral_value() or not 0 <= scaled <= FULL:
        raise MutantsError(f"the `{MUTATION}` floor is not a percentage with at most one decimal")
    return int(scaled)


def percent(value):
    """A value in tenths as a one-decimal number."""
    return decimal.Decimal(f"{value // 10}.{value % 10}")


def report(score, floor, missed_mutants, run_url):
    """The Markdown body of the issue or comment of CI-7.5."""
    listed = "".join(f"- `{description}`\n" for description in missed_mutants) or "none\n"
    run = f"\nRun: {run_url}\n" if run_url else ""
    return (
        "The mutation score of the mutation scope (T15) on `main` is below the floor of "
        "`quality-floors.json`.\n\n"
        f"Score: {percent(score)} %\n\nFloor: {percent(floor)} %\n\nMissed mutants:\n{listed}{run}"
    )


def run_diff(mutants, scope):
    """The `diff` mode: fails on a missed mutant in the mutation scope, warns on the others."""
    warnings = tuple(
        Annotation(Level.WARNING, "mutants", f"T15: missed outside the mutation scope: {description}")
        for description in missed(mutants, scope, in_scope=False)
    )
    errors = tuple(
        Annotation(Level.ERROR, "mutants", f"T15: missed in the mutation scope: {description}")
        for description in missed(mutants, scope, in_scope=True)
    )
    if errors:
        return Verdict(1, warnings + errors)
    summary = Note(f"{len(mutants)} mutants tested; none of the mutation scope was missed (T15).")
    return Verdict(0, (*warnings, summary))


def run_full(mutants, scope, floors_text, run_url):
    """The `full` mode: fails when the score is below the floor, with the report of CI-7.5."""
    score = score_tenths(mutants, scope)
    floor = read_floor(floors_text)
    summary = Note(f"Mutation score of the mutation scope: {percent(score)} % (floor {percent(floor)} %).")
    if score >= floor:
        return Verdict(0, (summary,))
    failure = Annotation(
        Level.ERROR, "mutants-full", f"T15: the score {percent(score)} % is below the floor {percent(floor)} %"
    )
    body = report(score, floor, missed(mutants, scope, in_scope=True), run_url)
    return Verdict(1, (summary, failure), body)


def emit(verdict, report_path=None):
    """Writes the findings of `verdict` to standard output, and its report to `report_path`;
    returns its exit status."""
    if verdict.report is not None and report_path is not None:
        pathlib.Path(report_path).write_text(verdict.report, encoding="utf-8")
    for finding in verdict.findings:
        print(finding.render())
    return verdict.status


def main(arguments):
    """Run one mode in the current directory."""
    try:
        if len(arguments) < 2 or arguments[0] not in ("diff", "full", "score"):
            print(__doc__, file=sys.stderr)
            return 1
        mutants = read_outcomes(pathlib.Path(arguments[1]).read_text(encoding="utf-8"))
        scope = frozenset(security_scope.security_scope(pathlib.Path(".")))
        if arguments[0] == "diff" and len(arguments) == 2:
            return emit(run_diff(mutants, scope))
        if arguments[0] == "score" and len(arguments) == 2:
            print(percent(score_tenths(mutants, scope)))
            return 0
        if arguments[0] == "full" and len(arguments) in (4, 5):
            floors_text = pathlib.Path(arguments[2]).read_text(encoding="utf-8")
            run_url = arguments[4] if len(arguments) == 5 else None
            return emit(run_full(mutants, scope, floors_text, run_url), arguments[3])
        print(__doc__, file=sys.stderr)
        return 1
    except (MutantsError, OSError) as error:
        return emit(Verdict(1, (Annotation(Level.ERROR, "mutants", str(error)),)))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
