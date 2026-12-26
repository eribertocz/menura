"""Unit tests of the catalogue check (spec/09-continuous-integration.md CI-3.4).

Run: python3 -m unittest discover -s scripts/ci -p 'test_check_catalogue.py'
Requires PyYAML.
"""
import contextlib
import io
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


DECLARED_SPECIFICATION = SPECIFICATION.replace(
    "| `format` | `cargo fmt --check` | Q3 | Yes |",
    "| `format` | `cargo fmt --check` | Q3, R8–R14, Contracts chapter | Yes |",
)

DECLARED_CI = """\
name: ci
on:
  pull_request:
jobs:
  changes:
    name: changes
    runs-on: ubuntu-latest
  format:
    # enforces: Q3, R8–R14
    name: format
    runs-on: ubuntu-latest
  platforms:
    # enforces: PLT-1
    name: platforms (${{ matrix.platform }})
    steps:
      - name: Check PLT-1 and WF-6.3
        run: echo x
"""

DECLARED_GUARDS = GUARDS.replace("  scope:\n", "  scope:\n    # enforces: WF-6.3\n")
DECLARED_WATCH = WATCH.replace("  dependency-watch:\n", "  dependency-watch:\n    # enforces:\n")


def declared(*texts):
    """The declaration differences of DECLARED_SPECIFICATION and the given workflow texts."""
    enforces = check_catalogue.catalogue_enforces(DECLARED_SPECIFICATION)
    return check_catalogue.declaration_differences(enforces, workflows(*texts))


class DeclarationTest(unittest.TestCase):
    """CI-3.4 and CS-2.6c: the declaration line of each job lists the Enforces column of its row."""

    def test_ci_3_4_reads_the_enforces_column_of_ci_1_and_none_for_ci_2(self):
        self.assertEqual(
            check_catalogue.catalogue_enforces(DECLARED_SPECIFICATION),
            ({"format": ("Q3", "R8–R14"), "platforms": ("PLT-1",), "scope": ("WF-6.3",)}, {"dependency-watch": ()}),
        )

    def test_ci_3_4_reads_the_first_line_inside_each_job_mapping(self):
        self.assertEqual(
            check_catalogue.declaration_lines(DECLARED_CI),
            {"format": ("Q3", "R8–R14"), "platforms": ("PLT-1",)},
        )
        self.assertEqual(check_catalogue.declaration_lines(DECLARED_WATCH), {"dependency-watch": ()})

    def test_ci_3_4_a_declaration_below_the_first_line_is_not_read(self):
        late = DECLARED_GUARDS.replace("    # enforces: WF-6.3\n", "").replace(
            "runs-on: ubuntu-latest\n", "runs-on: ubuntu-latest\n    # enforces: WF-6.3\n")
        self.assertEqual(check_catalogue.declaration_lines(late), {})

    def test_ci_3_4_matching_declarations_have_no_difference(self):
        self.assertEqual(declared(DECLARED_CI, DECLARED_GUARDS, DECLARED_WATCH), [])

    def test_ci_3_4_a_missing_declaration_line_is_a_difference(self):
        self.assertEqual(
            declared(DECLARED_CI, GUARDS, WATCH),
            [
                "job `scope` of workflow `workflow-guards` has no declaration line `# enforces: WF-6.3` "
                "as the first line of its mapping",
                "job `dependency-watch` of workflow `dependency-watch` has no declaration line `# enforces:` "
                "as the first line of its mapping",
            ],
        )

    def test_ci_3_4_a_declaration_that_differs_from_its_row_is_a_difference(self):
        for written in ("R8–R14, Q3", "Q3", "Q3, R8, R9, R10, R11, R12, R13, R14"):
            with self.subTest(written=written):
                ci = DECLARED_CI.replace("# enforces: Q3, R8–R14", f"# enforces: {written}")
                self.assertEqual(
                    declared(ci, DECLARED_GUARDS, DECLARED_WATCH),
                    [f"job `format` of workflow `ci` declares `{written}`, its row of CI-1 enforces `Q3, R8–R14`"],
                )

    def test_ci_3_4_the_changes_job_needs_no_declaration_line(self):
        enforces = check_catalogue.catalogue_enforces(DECLARED_SPECIFICATION)
        checks = [job.check for _, job, _ in check_catalogue.expected_declarations(enforces, workflows(DECLARED_CI))]
        self.assertEqual(checks, ["format", "platforms"])

    def run_main(self, ci, gate):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "spec").mkdir()
            (root / "spec" / "09-continuous-integration.md").write_text(DECLARED_SPECIFICATION, encoding="utf-8")
            if gate:
                (root / "spec" / "review-only.txt").write_text("", encoding="utf-8")
            folder = root / ".github" / "workflows"
            folder.mkdir(parents=True)
            for name, text in (("ci.yml", ci), ("guards.yml", DECLARED_GUARDS), ("watch.yml", DECLARED_WATCH)):
                (folder / name).write_text(text, encoding="utf-8")
            with contextlib.redirect_stdout(io.StringIO()) as output:
                status = check_catalogue.main([directory])
        return status, output.getvalue()

    def test_cs_2_6h_a_difference_is_a_warning_before_the_gate(self):
        status, output = self.run_main(DECLARED_CI.replace("# enforces: PLT-1", "# enforces: PLT-2"), gate=False)
        self.assertEqual(status, 0)
        self.assertIn("::warning title=check-catalogue::CS-2.6h: reported until spec/review-only.txt exists: "
                      "job `platforms` of workflow `ci` declares `PLT-2`", output)

    def test_ci_3_4_a_difference_fails_from_the_gate(self):
        status, output = self.run_main(DECLARED_CI.replace("# enforces: PLT-1", "# enforces: PLT-2"), gate=True)
        self.assertEqual(status, 1)
        self.assertIn("::error title=check-catalogue::CI-3.4, CS-2.6c: job `platforms` of workflow `ci`", output)

    def test_ci_3_4_matching_declarations_pass_from_the_gate(self):
        self.assertEqual(self.run_main(DECLARED_CI, gate=True)[0], 0)


SCHEDULED_SPECIFICATION = DECLARED_SPECIFICATION.replace(
    "| Check name | Schedule | Action |\n|---|---|---|\n"
    "| `dependency-watch` | Daily at 06:47 UTC (CI-6.6) | Runs `cargo deny` |",
    "| Check name | Schedule | Action | Enforces |\n|---|---|---|---|\n"
    "| `dependency-watch` | Daily at 06:47 UTC (CI-6.6) | Runs `cargo deny` | A1, CI-5.1–CI-5.3 |",
)

SCHEDULED_WATCH = WATCH.replace(
    "  dependency-watch:\n", "  dependency-watch:\n    # enforces: A1, CI-5.1–CI-5.3\n"
) + """  report:
    # enforces: A1, CI-5.1–CI-5.3
    runs-on: ubuntu-latest
"""


def scheduled(*texts):
    """The declaration differences of SCHEDULED_SPECIFICATION and the given workflow texts."""
    enforces = check_catalogue.catalogue_enforces(SCHEDULED_SPECIFICATION)
    return check_catalogue.declaration_differences(enforces, workflows(*texts))


class ScheduledDeclarationTest(unittest.TestCase):
    """CI-3.4 and CS-2.6c: the jobs of a CI-2 workflow declare the Enforces column of its row."""

    def test_ci_3_4_reads_the_enforces_column_of_ci_2(self):
        self.assertEqual(
            check_catalogue.catalogue_enforces(SCHEDULED_SPECIFICATION)[1],
            {"dependency-watch": ("A1", "CI-5.1–CI-5.3")},
        )

    def test_ci_3_4_matching_ci_2_declarations_have_no_difference(self):
        self.assertEqual(scheduled(DECLARED_CI, DECLARED_GUARDS, SCHEDULED_WATCH), [])

    def test_ci_3_4_a_ci_2_declaration_that_differs_from_its_row_is_a_difference(self):
        for written in ("", "A1", "CI-5.1–CI-5.3, A1", "A1, CI-5.1, CI-5.2, CI-5.3"):
            with self.subTest(written=written):
                watch = SCHEDULED_WATCH.replace(
                    "  report:\n    # enforces: A1, CI-5.1–CI-5.3\n", f"  report:\n    # enforces: {written}\n")
                self.assertEqual(
                    scheduled(DECLARED_CI, DECLARED_GUARDS, watch),
                    [f"job `report` of workflow `dependency-watch` declares `{written}`, "
                     "its row of CI-2 enforces `A1, CI-5.1–CI-5.3`"],
                )

    def test_ci_3_4_every_job_of_a_ci_2_workflow_needs_its_declaration_line(self):
        watch = SCHEDULED_WATCH.replace("  report:\n    # enforces: A1, CI-5.1–CI-5.3\n", "  report:\n")
        self.assertEqual(
            scheduled(DECLARED_CI, DECLARED_GUARDS, watch),
            ["job `report` of workflow `dependency-watch` has no declaration line "
             "`# enforces: A1, CI-5.1–CI-5.3` as the first line of its mapping"],
        )

    def test_ci_3_4_a_ci_2_difference_fails_from_the_gate(self):
        watch = SCHEDULED_WATCH.replace("  report:\n    # enforces: A1, CI-5.1–CI-5.3\n", "  report:\n    # enforces: A1\n")
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "spec").mkdir()
            (root / "spec" / "09-continuous-integration.md").write_text(SCHEDULED_SPECIFICATION, encoding="utf-8")
            (root / "spec" / "review-only.txt").write_text("", encoding="utf-8")
            folder = root / ".github" / "workflows"
            folder.mkdir(parents=True)
            for name, text in (("ci.yml", DECLARED_CI), ("guards.yml", DECLARED_GUARDS), ("watch.yml", watch)):
                (folder / name).write_text(text, encoding="utf-8")
            with contextlib.redirect_stdout(io.StringIO()) as output:
                status = check_catalogue.main([directory])
        self.assertEqual(status, 1)
        self.assertIn("::error title=check-catalogue::CI-3.4, CS-2.6c: job `report` of workflow `dependency-watch` "
                      "declares `A1`, its row of CI-2 enforces `A1, CI-5.1–CI-5.3`", output.getvalue())


if __name__ == "__main__":
    unittest.main()
