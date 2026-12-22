"""Unit tests of the catalogue check (spec/09-continuous-integration.md CI-3.4).

Run: python3 -m unittest discover -s scripts/ci -p 'test_check_catalogue.py'
Requires PyYAML.
"""
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_catalogue  # noqa: E402

SPECIFICATION = """\
# 9. Continuous integration

## CI-1 On every pull request and every push to `main`

| Check name | Command or mechanism | Enforces | Blocks |
|---|---|---|---|
| `format` | `cargo fmt --check` | Q3 | Yes |
| `platforms` | On every platform | PLT-1 | Yes |
| `scope` | Branch name prefix | WF-6.3 | Yes |

Text after the table that names `examples` in code.

## CI-2 Scheduled

| Check name | Schedule | Action |
|---|---|---|
| `dependency-watch` | Daily at 06:47 UTC (CI-6.6) | Runs `cargo deny` |

## CI-3 Rules

| `not-a-row` | in another section |
"""

PENDING = """
## CI-7 Test rigor jobs

- **CI-7.1** **`properties`.** A job of `ci`.
- **CI-7.4** **`generated-inputs`.** A scheduled workflow.
"""

CI = """\
name: ci
on:
  pull_request:
  push:
    branches: [main]
jobs:
  changes:
    name: changes
    runs-on: ubuntu-latest
  format:
    name: format
    runs-on: ubuntu-latest
  platforms:
    name: platforms (${{ matrix.platform }})
    runs-on: ${{ matrix.runner }}
"""

GUARDS = """\
name: workflow-guards
on:
  pull_request:
    branches: [main]
jobs:
  scope:
    runs-on: ubuntu-latest
"""

WATCH = """\
name: dependency-watch
on:
  schedule:
    - cron: "47 6 * * *"
jobs:
  dependency-watch:
    name: dependency-watch
    runs-on: ubuntu-latest
"""


def catalogue(specification=SPECIFICATION):
    """The CI-1 and CI-2 rows of a specification text."""
    return check_catalogue.catalogue_rows(specification)


def workflows(*texts):
    """The parsed workflows of the given texts."""
    return [check_catalogue.parse_workflow(text, f"workflow-{index}.yml") for index, text in enumerate(texts)]


class CatalogueTest(unittest.TestCase):
    """CI-3.4."""

    def test_ci_3_4_reads_the_rows_of_ci_1_and_ci_2_only(self):
        self.assertEqual(catalogue(), ({"format", "platforms", "scope"}, {"dependency-watch"}))

    def test_ci_3_4_matching_workflows_have_no_difference(self):
        self.assertEqual(check_catalogue.differences(catalogue(), workflows(CI, GUARDS, WATCH)), [])

    def test_ci_3_4_a_matrix_job_counts_once_by_the_name_before_its_parentheses(self):
        jobs, _ = check_catalogue.workflow_checks(workflows(CI, GUARDS, WATCH))
        self.assertIn("platforms", jobs)
        self.assertNotIn("platforms (${{ matrix.platform }})", jobs)

    def test_ci_3_4_the_changes_job_needs_no_row(self):
        jobs, _ = check_catalogue.workflow_checks(workflows(CI, GUARDS, WATCH))
        self.assertNotIn("changes", jobs)

    def test_ci_3_4_a_job_without_a_name_is_read_by_its_key(self):
        jobs, _ = check_catalogue.workflow_checks(workflows(CI, GUARDS, WATCH))
        self.assertIn("scope", jobs)

    def test_ci_3_4_a_pull_request_job_without_a_row_fails(self):
        extra = CI + "  examples:\n    name: examples\n    runs-on: ubuntu-latest\n"
        self.assertEqual(
            check_catalogue.differences(catalogue(), workflows(extra, GUARDS, WATCH)),
            ["job `examples` of a pull request workflow has no row in CI-1"],
        )

    def test_ci_3_4_a_ci_1_row_without_a_job_fails(self):
        specification = SPECIFICATION.replace(
            "| `scope` |", "| `benchmarks` | Benchmarks | R1 | Yes |\n| `scope` |"
        )
        self.assertEqual(
            check_catalogue.differences(catalogue(specification), workflows(CI, GUARDS, WATCH)),
            ["row `benchmarks` of CI-1 names no job of a pull request workflow"],
        )

    def test_ci_3_4_another_workflow_without_a_row_fails(self):
        other = WATCH.replace("dependency-watch", "ruleset-watch")
        self.assertEqual(
            check_catalogue.differences(catalogue(), workflows(CI, GUARDS, WATCH, other)),
            ["workflow `ruleset-watch` has no row in CI-2"],
        )

    def test_ci_3_4_a_ci_2_row_without_a_workflow_fails(self):
        self.assertEqual(
            check_catalogue.differences(catalogue(), workflows(CI, GUARDS)),
            ["row `dependency-watch` of CI-2 names no workflow"],
        )

    def test_ci_3_4_a_scheduled_workflow_is_not_read_for_jobs(self):
        _, others = check_catalogue.workflow_checks(workflows(CI, GUARDS, WATCH))
        self.assertEqual(others, {"dependency-watch"})

    def test_ci_3_4_a_workflow_without_a_name_is_read_by_its_file_name(self):
        unnamed = WATCH.replace("name: dependency-watch\non:", "on:")
        parsed = check_catalogue.parse_workflow(unnamed, "dependency-watch.yml")
        self.assertEqual(parsed.name, "dependency-watch")

    def test_ci_3_4_reads_the_workflows_of_a_directory(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "ci.yml").write_text(CI, encoding="utf-8")
            (root / "workflow-guards.yaml").write_text(GUARDS, encoding="utf-8")
            (root / "dependency-watch.yml").write_text(WATCH, encoding="utf-8")
            (root / "notes.txt").write_text("not a workflow", encoding="utf-8")
            parsed = check_catalogue.read_workflows(root)
        self.assertEqual(check_catalogue.differences(catalogue(), parsed), [])

    def test_ci_7_6_a_check_of_ci_7_needs_no_row_until_ci_1_and_ci_2_list_it(self):
        specification = SPECIFICATION + PENDING
        pending = check_catalogue.pending_checks(specification)
        self.assertEqual(pending, {"properties", "generated-inputs"})
        job = CI + "  properties:\n    name: properties\n    runs-on: ubuntu-latest\n"
        scheduled = WATCH.replace("dependency-watch", "generated-inputs")
        found = workflows(job, GUARDS, WATCH, scheduled)
        self.assertEqual(check_catalogue.differences(catalogue(specification), found, pending), [])
        self.assertEqual(
            check_catalogue.differences(catalogue(specification), found),
            [
                "job `properties` of a pull request workflow has no row in CI-1",
                "workflow `generated-inputs` has no row in CI-2",
            ],
        )

    def test_ci_7_6_the_exception_ends_once_ci_1_or_ci_2_lists_the_name(self):
        specification = (SPECIFICATION + PENDING).replace(
            "| `scope` | Branch name prefix | WF-6.3 | Yes |",
            "| `scope` | Branch name prefix | WF-6.3 | Yes |\n| `generated-inputs` | Misplaced | CI-7.4 | No |",
        )
        pending = check_catalogue.pending_checks(specification)
        scheduled = WATCH.replace("dependency-watch", "generated-inputs")
        found = workflows(CI, GUARDS, WATCH, scheduled)
        self.assertEqual(
            check_catalogue.differences(catalogue(specification), found, pending),
            [
                "row `generated-inputs` of CI-1 names no job of a pull request workflow",
                "workflow `generated-inputs` has no row in CI-2",
            ],
        )

    def test_ci_7_6_only_the_items_of_ci_7_are_pending(self):
        elsewhere = SPECIFICATION.replace("## CI-3 Rules", "## CI-3 Rules\n\n- **CI-7.1** **`other`.** Not in CI-7.")
        self.assertEqual(check_catalogue.pending_checks(elsewhere), set())

    def test_ci_3_4_a_specification_without_its_table_fails(self):
        with self.assertRaises(check_catalogue.CatalogueError):
            catalogue(SPECIFICATION.replace("## CI-2 Scheduled", "## Scheduled"))


if __name__ == "__main__":
    unittest.main()
