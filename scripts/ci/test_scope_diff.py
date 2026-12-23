"""Unit tests of the diff restricted to the mutation scope (spec/05-engineering-standards.md T15,
spec/09-continuous-integration.md CI-7.3).

Run: python3 -m unittest discover -s scripts/ci -p 'test_scope_diff.py'
"""
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import scope_diff  # noqa: E402

IN_SCOPE = "crates/security/src/reads.rs"
OUTSIDE = "crates/generator-clickhouse/src/steps.rs"
SCOPE = frozenset({IN_SCOPE})


def changed(path):
    """The section of a one-line change to `path`."""
    return (
        f"diff --git a/{path} b/{path}\n"
        "index 1111111..2222222 100644\n"
        f"--- a/{path}\n"
        f"+++ b/{path}\n"
        "@@ -1 +1 @@\n"
        "-old\n"
        "+new\n"
    )


def deleted(path):
    """The section of the deletion of `path`."""
    return (
        f"diff --git a/{path} b/{path}\n"
        "deleted file mode 100644\n"
        "index 1111111..0000000\n"
        f"--- a/{path}\n"
        "+++ /dev/null\n"
        "@@ -1 +0,0 @@\n"
        "-old\n"
    )


class RestrictTest(unittest.TestCase):
    def test_t15_only_the_files_of_the_mutation_scope_are_kept(self):
        diff = changed(OUTSIDE) + changed(IN_SCOPE) + changed("crates/e4-plan/src/layout.rs")
        self.assertEqual(scope_diff.restrict(diff, SCOPE), changed(IN_SCOPE))

    def test_t15_a_line_that_looks_like_a_header_inside_a_hunk_stays_in_its_section(self):
        section = changed(IN_SCOPE).replace("+new\n", "+++ b/crates/other.rs\n")
        self.assertEqual(scope_diff.restrict(section + changed(OUTSIDE), SCOPE), section)

    def test_t15_a_deleted_file_is_judged_by_its_old_path(self):
        self.assertEqual(scope_diff.restrict(deleted(IN_SCOPE), SCOPE), deleted(IN_SCOPE))
        self.assertEqual(scope_diff.restrict(deleted(OUTSIDE), SCOPE), "")

    def test_ci_7_3_a_diff_without_files_of_the_scope_is_empty(self):
        self.assertEqual(scope_diff.restrict(changed(OUTSIDE), SCOPE), "")
        self.assertEqual(scope_diff.restrict("", SCOPE), "")


class MainTest(unittest.TestCase):
    def test_t15_the_scope_is_the_security_scope_of_the_repository(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source = root / IN_SCOPE
            source.parent.mkdir(parents=True)
            source.write_text("//! Reads.\n", encoding="utf-8")
            diff = root / "rust.diff"
            diff.write_text(changed(OUTSIDE) + changed(IN_SCOPE), encoding="utf-8")
            output = root / "scope.diff"

            status = scope_diff.main([str(diff), str(output), str(root)])

            self.assertEqual(status, 0)
            self.assertEqual(output.read_text(encoding="utf-8"), changed(IN_SCOPE))

    def test_t15_a_wrong_number_of_arguments_exits_2(self):
        self.assertEqual(scope_diff.main([]), 2)


if __name__ == "__main__":
    unittest.main()
