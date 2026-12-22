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


class CatalogueError(Exception):
    """A table of the catalogue or a workflow cannot be read."""


class Workflow(NamedTuple):
    """The facts of one workflow file that the catalogue is compared with."""

    name: str
    runs_on_pull_requests: bool
    jobs: frozenset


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
    return Workflow(name, PULL_REQUEST_TRIGGER in triggers(document), jobs)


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


def main(arguments):
    """Compare the catalogue of the repository at the optional root with its workflows."""
    root = pathlib.Path(arguments[0] if arguments else ".")
    try:
        text = (root / SPECIFICATION).read_text(encoding="utf-8")
        rows = catalogue_rows(text)
        messages = differences(rows, read_workflows(root / WORKFLOWS), pending_checks(text))
    except (CatalogueError, OSError) as error:
        print(f"::error title=check-catalogue::CI-3.4: {error}")
        return 1
    for message in messages:
        print(f"::error title=check-catalogue::CI-3.4: {message}")
    if not messages:
        print("The jobs and workflows of .github/workflows/ match the rows of CI-1 and CI-2 (CI-3.4).")
    return 1 if messages else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
