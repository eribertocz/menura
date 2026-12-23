"""Coverage check (spec/09-continuous-integration.md CI-7.2 `coverage`, rules T13 and T14 of
spec/05-engineering-standards.md).

Reads the JSON export of `cargo llvm-cov report --branch --json` over `cargo test` and the
conformance suite, and `quality-floors.json` of the commit judged and of its base:

- every crate of the workspace except `menura-conformance-runner` and `menura-benchmarks` has a
  line floor and a branch floor, and its measured line and branch coverage, in percent truncated
  to one decimal, are not below them (T13);
- no floor of the base commit's file is lowered, and no entry of a crate that still exists is
  removed; no floor is above the value measured on the commit judged (T13);
- the `mutation` floor of the base commit's file is not lowered or removed (T15);
- every branch of a file of the security scope (`security_scope.py`) is covered, unless its
  function is listed under `branch_exemptions` with its file and a reason (T14).

It reports every crate whose measured value exceeds its floor by one point or more (T13).

A crate's coverage is the sum over its files under `crates/<crate>/`. A crate with no line or no
branch counts as 100 %. The function of an uncovered branch is the nearest `fn` that starts on or
before the branch's line.

`measure` prints the floors the commit would set: the measured values of every crate, the
`branch_exemptions` and `mutation` of the floors file kept as they are.

Usage:
  python3 scripts/ci/check_coverage.py check <coverage.json> <floors.json> [<base-floors.json>]
  python3 scripts/ci/check_coverage.py measure <coverage.json> <floors.json>
The current directory is the repository root. A base file that does not exist is a base without
floors (the commit that adds the file).
Exit status: 0 when every rule holds, 1 on a failure or an unreadable input.
"""
import decimal
import json
import pathlib
import re
import sys
import tomllib

# A sibling script: `python3 -I` does not put this folder on the module path.
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import security_scope  # noqa: E402

FLOORS_FILE = "quality-floors.json"
COVERAGE = "coverage"
EXEMPTIONS = "branch_exemptions"
MUTATION = "mutation"
LINE = "line"
BRANCH = "branch"
KINDS = (LINE, BRANCH)
# T13: the crates whose coverage is not measured.
UNMEASURED = frozenset({"menura-conformance-runner", "menura-benchmarks"})
CRATES = pathlib.Path("crates")
# A value in percent has one decimal: 1,000 tenths are 100 %.
FULL = 1000
REPORT_MARGIN = 10
FUNCTION = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?fn\s+(\w+)")


class CoverageError(Exception):
    """An input of the check cannot be read."""


def tenths(covered, count):
    """`covered` over `count` in tenths of a percent, truncated; 1,000 when `count` is zero."""
    if count == 0:
        return FULL
    return covered * FULL // count


def percent(value):
    """A value in tenths as the one-decimal number of the floors file."""
    return decimal.Decimal(f"{value // 10}.{value % 10}")


def floor_tenths(value, where):
    """A floor of the floors file in tenths; it is a number with at most one decimal."""
    if isinstance(value, bool) or not isinstance(value, (int, decimal.Decimal)):
        raise CoverageError(f"{where} is not a number")
    scaled = decimal.Decimal(value) * 10
    if scaled != scaled.to_integral_value() or not 0 <= scaled <= FULL:
        raise CoverageError(f"{where} is not a percentage with at most one decimal")
    return int(scaled)


def crate_names(root):
    """The package name of each crate directory under `crates/`, by directory name."""
    names = {}
    for manifest in sorted((root / CRATES).glob("*/Cargo.toml")):
        package = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {})
        if "name" in package:
            names[manifest.parent.name] = package["name"]
    return names


def relative_path(file_name, root):
    """A file of the coverage export relative to `root`, as a POSIX path, or None outside it."""
    path = pathlib.PurePath(file_name)
    try:
        return pathlib.PurePath(path.relative_to(root.resolve())).as_posix()
    except ValueError:
        return None if path.is_absolute() else path.as_posix()


def read_coverage(text, root):
    """The files of the coverage export: relative path to its `summary` and `branches`."""
    try:
        document = json.loads(text)
        files = document["data"][0]["files"]
    except (json.JSONDecodeError, KeyError, IndexError, TypeError) as error:
        raise CoverageError(f"the coverage export cannot be read: {error}") from error
    result = {}
    for entry in files:
        path = relative_path(entry["filename"], root)
        if path is not None:
            result[path] = entry
    return result


def crate_of(path, names):
    """The package of a file under `crates/<directory>/`, or None."""
    parts = pathlib.PurePosixPath(path).parts
    if len(parts) > 2 and parts[0] == CRATES.name:
        return names.get(parts[1])
    return None


def measured(files, names):
    """The measured line and branch coverage of every measured crate, in tenths."""
    totals = {name: {kind: [0, 0] for kind in KINDS} for name in names.values() if name not in UNMEASURED}
    for path, entry in files.items():
        crate = crate_of(path, names)
        if crate not in totals:
            continue
        summary = entry["summary"]
        for kind, key in ((LINE, "lines"), (BRANCH, "branches")):
            totals[crate][kind][0] += summary[key]["covered"]
            totals[crate][kind][1] += summary[key]["count"]
    return {crate: {kind: tenths(*counts[kind]) for kind in KINDS} for crate, counts in totals.items()}


def read_floors(text, where):
    """The parsed floors file: its `coverage` floors in tenths, and the document itself."""
    try:
        document = json.loads(text, parse_float=decimal.Decimal)
    except json.JSONDecodeError as error:
        raise CoverageError(f"{where} is not valid JSON: {error}") from error
    coverage = document.get(COVERAGE) if isinstance(document, dict) else None
    if not isinstance(coverage, dict):
        raise CoverageError(f"{where} has no `{COVERAGE}` object")
    floors = {}
    for crate, values in coverage.items():
        if not isinstance(values, dict) or set(values) != set(KINDS):
            raise CoverageError(f"{where}: `{crate}` needs exactly `{LINE}` and `{BRANCH}`")
        floors[crate] = {kind: floor_tenths(values[kind], f"{where}: {crate}.{kind}") for kind in KINDS}
    return floors, document


def floor_failures(measures, floors, base_floors):
    """One message per T13 failure: a missing entry, a value below its floor (which includes a
    floor raised above the measured value), a lowered floor, a removed entry."""
    messages = []
    for crate in sorted(measures):
        if crate not in floors:
            messages.append(f"`{crate}` has no entry in {FLOORS_FILE}")
            continue
        for kind in KINDS:
            value, floor = measures[crate][kind], floors[crate][kind]
            # A floor raised above the measured value fails here too: the crate is below it.
            if value < floor:
                messages.append(f"`{crate}` {kind} coverage {percent(value)} % is below its floor {percent(floor)} %")
    for crate in sorted(base_floors):
        if crate not in floors:
            if crate in measures:
                messages.append(f"the entry of `{crate}` of the base commit's {FLOORS_FILE} is removed")
            continue
        for kind in KINDS:
            if floors[crate][kind] < base_floors[crate][kind]:
                messages.append(
                    f"`{crate}` {kind} floor is lowered from {percent(base_floors[crate][kind])} % "
                    f"to {percent(floors[crate][kind])} %"
                )
    return messages


def mutation_failures(document, base_document):
    """One message when the `mutation` floor of the base commit's file is lowered or removed
    (T15). A base without it (the commit that adds the file) sets no limit."""
    if MUTATION not in base_document:
        return []
    base_floor = floor_tenths(base_document[MUTATION], f"the base commit's {FLOORS_FILE}: {MUTATION}")
    if MUTATION not in document:
        return [f"the `{MUTATION}` floor of the base commit's {FLOORS_FILE} is removed"]
    floor = floor_tenths(document[MUTATION], f"{FLOORS_FILE}: {MUTATION}")
    if floor < base_floor:
        return [f"the `{MUTATION}` floor is lowered from {percent(base_floor)} % to {percent(floor)} %"]
    return []


def raisable(measures, floors):
    """One message per measured value that exceeds its floor by one point or more."""
    messages = []
    for crate in sorted(measures):
        for kind in KINDS:
            floor = floors.get(crate, {}).get(kind)
            if floor is not None and measures[crate][kind] - floor >= REPORT_MARGIN:
                messages.append(
                    f"`{crate}` {kind} coverage {percent(measures[crate][kind])} % exceeds its floor "
                    f"{percent(floor)} % by one point or more"
                )
    return messages


def read_exemptions(document):
    """The `(file, function)` pairs of `branch_exemptions`; each entry has a non-empty reason."""
    entries = document.get(EXEMPTIONS, [])
    if not isinstance(entries, list):
        raise CoverageError(f"`{EXEMPTIONS}` is not a list")
    exemptions = set()
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {"file", "function", "reason"}:
            raise CoverageError(f"every `{EXEMPTIONS}` entry has exactly `file`, `function` and `reason`")
        if not all(isinstance(entry[key], str) and entry[key].strip() for key in entry):
            raise CoverageError(f"the `{EXEMPTIONS}` entry {entry} has an empty member")
        exemptions.add((entry["file"], entry["function"]))
    return exemptions


def enclosing_function(lines, line_number):
    """The name of the nearest `fn` that starts on or before `line_number` (1-based), or `?`."""
    for index in range(min(line_number, len(lines)) - 1, -1, -1):
        match = FUNCTION.match(lines[index])
        if match:
            return match.group(1)
    return "?"


def uncovered_branches(entry):
    """The lines of the branches of a coverage file entry that were not taken both ways. The
    export repeats a branch once per binary that holds it (the unit tests, each integration test,
    the conformance runner): the counts of one region are added up before they are judged."""
    counts = {}
    for branch in entry.get("branches", []):
        region = tuple(branch[:4])
        true_count, false_count = counts.get(region, (0, 0))
        counts[region] = (true_count + branch[4], false_count + branch[5])
    return sorted({region[0] for region, (taken, not_taken) in counts.items() if taken == 0 or not_taken == 0})


def scope_failures(files, scope, exemptions, read_source):
    """One message per function of the security scope with an uncovered branch that is not
    exempted (T14), and one per exemption that names no file of the scope."""
    messages = []
    for path in scope:
        # A file absent from the export has no code to cover (a module of declarations only).
        entry = files.get(path)
        if entry is None:
            continue
        source = read_source(path).splitlines()
        uncovered = {}
        for line in uncovered_branches(entry):
            uncovered.setdefault(enclosing_function(source, line), []).append(line)
        for function, lines in sorted(uncovered.items()):
            if (path, function) not in exemptions:
                listed = ", ".join(str(line) for line in lines)
                messages.append(f"`{path}` `{function}` has an uncovered branch on line {listed}")
    for path, function in sorted(exemptions):
        if path not in scope:
            messages.append(f"the `{EXEMPTIONS}` entry `{path}` `{function}` names no file of the security scope")
    return messages


def floors_document(measures, document):
    """The floors file with the measured values of every crate, the rest kept."""
    result = dict(document)
    result[COVERAGE] = {
        crate: {kind: percent(measures[crate][kind]) for kind in KINDS} for crate in sorted(measures)
    }
    return result


def encode(document):
    """The floors file text: two-space indentation and one line feed at the end."""
    def default(value):
        if isinstance(value, decimal.Decimal):
            return float(value)
        raise TypeError(f"{value!r} is not JSON")
    return json.dumps(document, indent=2, default=default) + "\n"


def read_text(path):
    """The text of a file; a missing file is an error."""
    try:
        return pathlib.Path(path).read_text(encoding="utf-8")
    except OSError as error:
        raise CoverageError(f"{path} cannot be read: {error}") from error


def check(coverage_path, floors_path, base_path, root):
    """The failure messages and the report messages of the commit."""
    names = crate_names(root)
    files = read_coverage(read_text(coverage_path), root)
    measures = measured(files, names)
    floors, document = read_floors(read_text(floors_path), str(floors_path))
    base_floors, base_document = {}, {}
    if base_path is not None and pathlib.Path(base_path).exists():
        base_floors, base_document = read_floors(read_text(base_path), f"the base commit's {FLOORS_FILE}")
    failures = floor_failures(measures, floors, base_floors)
    failures += mutation_failures(document, base_document)
    scope = security_scope.security_scope(root)
    failures += scope_failures(files, scope, read_exemptions(document), lambda path: read_text(root / path))
    return failures, raisable(measures, floors)


def main(arguments):
    """Run `check` or `measure` in the current directory."""
    root = pathlib.Path(".")
    try:
        if len(arguments) in (3, 4) and arguments[0] == "check":
            base = arguments[3] if len(arguments) == 4 else None
            failures, reports = check(arguments[1], arguments[2], base, root)
        elif len(arguments) == 3 and arguments[0] == "measure":
            measures = measured(read_coverage(read_text(arguments[1]), root), crate_names(root))
            _, document = read_floors(read_text(arguments[2]), arguments[2])
            print(encode(floors_document(measures, document)), end="")
            return 0
        else:
            print(__doc__, file=sys.stderr)
            return 1
    except CoverageError as error:
        print(f"::error title=coverage::{error}")
        return 1
    for message in reports:
        print(f"::notice title=coverage::T13: {message}")
    for message in failures:
        print(f"::error title=coverage::{message}")
    if not failures:
        print("Every crate meets its coverage floors, and every branch of the security scope is covered (T13, T14).")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
