"""Catalogue check (spec/09-continuous-integration.md CI-1 `check-catalogue`, rule CI-3.4).

The catalogue of the specification matches the workflows of `.github/workflows/`:

- every job of a workflow that runs on pull requests (`ci`, `python`, `workflow-guards`) has a
  row in CI-1, and every row of CI-1 names such a job;
- every other workflow has a row in CI-2, and every row of CI-2 names one.

The jobs and workflows of the test rigor checks of CI-7 (`- **CI-7.n** **`name`.**`) are
catalogued by CI-7 itself until the specification adds their rows to CI-1 and CI-2 after their
implementation is merged (CI-7.6): a job or workflow named there needs no row yet.

A job is read by its check name, its `name` or else its key; a job of a matrix counts once, by
the name before its parentheses (`platforms (${{ matrix.platform }})` is `platforms`). The job
`changes`, which only detects a text-only change for the others (CI-6.2), needs no row. A
workflow is read by its `name`, or else by its file name without the extension. A workflow runs
on pull requests when `pull_request` is one of its triggers.

Declaration lines (CS-2.6c, CI-3.4). The first line inside the mapping of each job is its
declaration line, `# enforces: <ID>, <ID>, …`: the rule IDs and ranges of the `Enforces` column of
its row, in the order and spelling of the row. A job of a pull request workflow is compared with
its row of CI-1; each job of another workflow with the row of its workflow in CI-2, whose
`Enforces` column is read like the one of CI-1 (a table without that column declares no rule ID,
`# enforces:`). Words of the column that are no rule ID or range (`Contracts chapter`) are not
declared. From the gate of CS-2.6h, the
existence of `spec/review-only.txt`, a missing or different declaration line fails the check;
before it, each difference is reported as a warning and never fails.

Usage: python3 scripts/ci/check_catalogue.py [repository-root]
Exit status: 0 when the catalogue matches, 1 on any difference or an unreadable input.
Requires PyYAML.
"""
import pathlib
import re
import sys
from typing import NamedTuple

import yaml

SPECIFICATION = pathlib.Path("spec") / "09-continuous-integration.md"
WORKFLOWS = pathlib.Path(".github") / "workflows"
WORKFLOW_SUFFIXES = (".yml", ".yaml")
PULL_REQUEST_TRIGGER = "pull_request"
# CI-6.2: the job that only decides whether a pull request is a text-only change.
CHANGES_JOB = "changes"
PULL_REQUEST_TABLE = "CI-1"
SCHEDULED_TABLE = "CI-2"
PENDING_SECTION = "CI-7"
PENDING_ITEM = re.compile(r"^- \*\*CI-7\.\d+\*\* \*\*`([^`]+)`\.\*\*")
SECTION = re.compile(r"^## (CI-\d+)\b")
ROW_NAME = re.compile(r"^\|\s*`([^`]+)`\s*\|")
MATRIX_SUFFIX = re.compile(r"\s*\(.*\)\s*$")
# CS-2.6h: the file whose existence binds the declaration lines.
GATE_FILE = pathlib.Path("spec") / "review-only.txt"
ENFORCES_HEADER = "Enforces"
TABLE_ROW = re.compile(r"^\|.*\|\s*$")
DECLARATION = re.compile(r"^\s*# enforces:(?: (.*?))?\s*$")
DECLARATION_SEPARATOR = ", "
JOBS_KEY = re.compile(r"^jobs:\s*$")
MAPPING_KEY = re.compile(r"^(\s+)([A-Za-z0-9_.-]+):\s*(?:#.*)?$")
# A rule ID (`Q3`, `E6-5.4`, `CS-2.6c`) or a range of rule IDs written with an en dash (`R8–R14`).
RULE_ID = r"(?:[A-Z]{1,4}\d+(?:\.\d+)*[a-z]?|[A-Z]{1,4}\d?[A-Z]?-\d+(?:\.\d+)*[a-z]?)"
RULE_ITEM = re.compile(rf"{RULE_ID}(?:–{RULE_ID})?")


class CatalogueError(Exception):
    """A table of the catalogue or a workflow cannot be read."""


class Job(NamedTuple):
    """One job of a workflow: its check name and its declared rule items, `None` without a
    declaration line (CS-2.6c)."""

    check: str
    declaration: tuple | None


class Workflow(NamedTuple):
    """The facts of one workflow file that the catalogue is compared with."""

    name: str
    runs_on_pull_requests: bool
    jobs: frozenset
    declarations: tuple = ()


def table_rows(specification_text, section):
    """The check names in the first column of the table of `section` (`CI-1`, `CI-2`)."""
    rows = set()
    found = False
    current = None
    for line in specification_text.splitlines():
        heading = SECTION.match(line)
        if heading:
            current = heading.group(1)
            found = found or current == section
            continue
        match = ROW_NAME.match(line)
        if current == section and match:
            rows.add(match.group(1))
    if not found or not rows:
        raise CatalogueError(f"{SPECIFICATION} has no table under `## {section}`")
    return rows


def pending_checks(specification_text):
    """The check names of the items of CI-7, catalogued there until CI-1 and CI-2 list them
    (CI-7.6)."""
    names = set()
    current = None
    for line in specification_text.splitlines():
        heading = SECTION.match(line)
        if heading:
            current = heading.group(1)
            continue
        match = PENDING_ITEM.match(line)
        if current == PENDING_SECTION and match:
            names.add(match.group(1))
    return names


def table_enforces(specification_text, section):
    """The rule items of the `Enforces` column of each row of the table of `section`, by check
    name; every row maps to `()` when the table has no such column."""
    enforces = {}
    column = None
    current = None
    for line in specification_text.splitlines():
        heading = SECTION.match(line)
        if heading:
            current = heading.group(1)
            continue
        if current != section or not TABLE_ROW.match(line):
            continue
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        match = ROW_NAME.match(line)
        if match:
            enforces[match.group(1)] = rule_items(cells[column]) if column is not None else ()
        elif column is None and ENFORCES_HEADER in cells:
            column = cells.index(ENFORCES_HEADER) - len(cells)
    return enforces


def rule_items(text):
    """The rule IDs and ranges of a column or a declaration, in order, separated by `, `; any
    other words are dropped."""
    return tuple(item.strip() for item in text.split(DECLARATION_SEPARATOR) if RULE_ITEM.fullmatch(item.strip()))


def catalogue_enforces(specification_text):
    """The `Enforces` items of the rows of CI-1 and of CI-2, by check name."""
    return (
        table_enforces(specification_text, PULL_REQUEST_TABLE),
        table_enforces(specification_text, SCHEDULED_TABLE),
    )


def catalogue_rows(specification_text):
    """The check names of the rows of CI-1 and of CI-2."""
    return table_rows(specification_text, PULL_REQUEST_TABLE), table_rows(specification_text, SCHEDULED_TABLE)


def triggers(document):
    """The trigger names of a parsed workflow; YAML 1.1 reads the key `on` as True."""
    value = document.get("on", document.get(True))
    if isinstance(value, str):
        return {value}
    if isinstance(value, (list, dict)):
        return set(value)
    return set()


def check_name(key, job):
    """The check name of a job, without the platform of a matrix entry."""
    name = job.get("name", key) if isinstance(job, dict) else key
    return MATRIX_SUFFIX.sub("", str(name))


def parse_workflow(text, file_name):
    """The Workflow of one workflow file's text; `file_name` names a workflow without a `name`."""
    try:
        document = yaml.safe_load(text)
    except yaml.YAMLError as error:
        raise CatalogueError(f"{file_name} is not valid YAML: {error}") from error
    if not isinstance(document, dict) or not isinstance(document.get("jobs"), dict):
        raise CatalogueError(f"{file_name} has no `jobs` mapping")
    name = str(document.get("name") or pathlib.PurePath(file_name).stem)
    jobs = frozenset(check_name(key, job) for key, job in document["jobs"].items())
    lines = declaration_lines(text)
    declarations = tuple(
        Job(check_name(key, job), lines.get(str(key))) for key, job in document["jobs"].items()
    )
    return Workflow(name, PULL_REQUEST_TRIGGER in triggers(document), jobs, declarations)


def declaration_lines(text):
    """The declared rule items of each job key of a workflow's text, read from the first line
    inside the job's mapping; a job without a declaration line is absent (CS-2.6c)."""
    lines = text.splitlines()
    declarations = {}
    indent = None
    inside_jobs = False
    for number, line in enumerate(lines):
        if JOBS_KEY.match(line):
            inside_jobs = True
            continue
        if not inside_jobs or not line.strip():
            continue
        if not line[0].isspace():
            inside_jobs = False
            continue
        key = MAPPING_KEY.match(line)
        if key and indent is None:
            indent = key.group(1)
        if key and key.group(1) == indent and number + 1 < len(lines):
            declaration = DECLARATION.match(lines[number + 1])
            if declaration:
                declarations[key.group(2)] = rule_items(declaration.group(1) or "")
    return declarations


def read_workflows(directory):
    """The Workflow of every `.yml` and `.yaml` file of `directory`, sorted by file name."""
    paths = sorted(path for path in directory.iterdir() if path.suffix in WORKFLOW_SUFFIXES)
    return [parse_workflow(path.read_text(encoding="utf-8"), path.name) for path in paths]


def workflow_checks(workflows):
    """The job check names of the pull request workflows, `changes` aside, and the names of the
    other workflows."""
    jobs = set()
    others = set()
    for workflow in workflows:
        if workflow.runs_on_pull_requests:
            jobs |= workflow.jobs - {CHANGES_JOB}
        else:
            others.add(workflow.name)
    return jobs, others


def differences(rows, workflows, pending=frozenset()):
    """One message per difference between the catalogue rows and the workflows, sorted; a job
    or workflow named in `pending` (CI-7) needs no row while neither CI-1 nor CI-2 lists it
    (CI-7.6): once either table lists the name, it is checked like any other."""
    pull_request_rows, scheduled_rows = rows
    jobs, others = workflow_checks(workflows)
    still_pending = set(pending) - pull_request_rows - scheduled_rows
    jobs -= still_pending
    others -= still_pending
    messages = [f"job `{name}` of a pull request workflow has no row in {PULL_REQUEST_TABLE}"
                for name in sorted(jobs - pull_request_rows)]
    messages += [f"row `{name}` of {PULL_REQUEST_TABLE} names no job of a pull request workflow"
                 for name in sorted(pull_request_rows - jobs)]
    messages += [f"workflow `{name}` has no row in {SCHEDULED_TABLE}" for name in sorted(others - scheduled_rows)]
    messages += [f"row `{name}` of {SCHEDULED_TABLE} names no workflow" for name in sorted(scheduled_rows - others)]
    return messages


def expected_declarations(enforces, workflows, pending=frozenset()):
    """`(workflow, job, expected items)` of every job that needs a declaration line: each job of
    a pull request workflow with a row in CI-1, `changes` and pending checks aside, and each job
    of another workflow with a row in CI-2 (CS-2.6c, CI-3.4)."""
    pull_request_enforces, scheduled_enforces = enforces
    expected = []
    for workflow in workflows:
        for job in workflow.declarations:
            if workflow.runs_on_pull_requests:
                if job.check != CHANGES_JOB and job.check not in pending and job.check in pull_request_enforces:
                    expected.append((workflow, job, pull_request_enforces[job.check]))
            elif workflow.name in scheduled_enforces:
                expected.append((workflow, job, scheduled_enforces[workflow.name]))
    return expected


def declaration_line(items):
    """The declaration line of a job that enforces `items` (CS-2.6c), without its indentation."""
    return f"# enforces: {DECLARATION_SEPARATOR.join(items)}".rstrip()


def declaration_differences(enforces, workflows, pending=frozenset()):
    """One message per job whose declaration line is missing or differs from the `Enforces`
    column of its row (CS-2.6c, CI-3.4), in workflow and job order."""
    messages = []
    for workflow, job, items in expected_declarations(enforces, workflows, pending):
        table = PULL_REQUEST_TABLE if workflow.runs_on_pull_requests else SCHEDULED_TABLE
        written = DECLARATION_SEPARATOR.join(items)
        if job.declaration is None:
            messages.append(
                f"job `{job.check}` of workflow `{workflow.name}` has no declaration line "
                f"`{declaration_line(items)}` as the first line of its mapping"
            )
        elif job.declaration != items:
            messages.append(
                f"job `{job.check}` of workflow `{workflow.name}` declares "
                f"`{DECLARATION_SEPARATOR.join(job.declaration)}`, its row of {table} enforces `{written}`"
            )
    return messages


def main(arguments):
    """Compare the catalogue of the repository at the optional root with its workflows."""
    root = pathlib.Path(arguments[0] if arguments else ".")
    try:
        text = (root / SPECIFICATION).read_text(encoding="utf-8")
        rows = catalogue_rows(text)
        found = read_workflows(root / WORKFLOWS)
        pending = pending_checks(text) - rows[0] - rows[1]
        messages = differences(rows, found, pending)
        declarations = declaration_differences(catalogue_enforces(text), found, pending)
    except (CatalogueError, OSError) as error:
        print(f"::error title=check-catalogue::CI-3.4: {error}")
        return 1
    gated = (root / GATE_FILE).is_file()
    for message in messages:
        print(f"::error title=check-catalogue::CI-3.4: {message}")
    for message in declarations:
        if gated:
            print(f"::error title=check-catalogue::CI-3.4, CS-2.6c: {message}")
        else:
            print(f"::warning title=check-catalogue::CS-2.6h: reported until {GATE_FILE} exists: {message}")
    failing = messages + (declarations if gated else [])
    if not failing:
        print("The jobs and workflows of .github/workflows/ match the rows of CI-1 and CI-2 (CI-3.4).")
    return 1 if failing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
