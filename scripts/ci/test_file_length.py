"""Unit tests of the file length check. Run: python3 -m unittest discover -s scripts/ci -p 'test_file_length.py'"""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_file_length  # noqa: E402

SOURCE = "crates/e4-plan/src/lib.rs"
TEST = "crates/e4-plan/tests/derived.rs"
TOOL = "crates/conformance-runner/src/runner.rs"


class FileLengthTest(unittest.TestCase):
    """Q5."""

    def test_q5_file_within_the_target_passes(self):
        self.assertEqual(check_file_length.find_problems({SOURCE: 400}, {}), [])

    def test_q5_source_file_over_the_target_fails(self):
        self.assertEqual(
            check_file_length.find_problems({SOURCE: 401}, {}),
            [f"{SOURCE}: 401 lines, over the target of 400 (Q5): split it"],
        )

    def test_q5_allowed_test_file_at_its_count_passes(self):
        self.assertEqual(check_file_length.find_problems({TEST: 439}, {TEST: (439, "test file")}), [])

    def test_q5_allowed_tool_file_at_its_count_passes(self):
        self.assertEqual(check_file_length.find_problems({TOOL: 415}, {TOOL: (415, "tool")}), [])

    def test_q5_allowed_file_that_grows_fails(self):
        found = check_file_length.find_problems({TEST: 440}, {TEST: (439, "test file")})
        self.assertEqual(found, [f"{TEST}: 440 lines, more than the 439 it is allowed: split it"])

    def test_q5_allowed_file_that_shrinks_needs_a_lower_entry(self):
        found = check_file_length.find_problems({TEST: 420}, {TEST: (439, "test file")})
        self.assertEqual(found, [f"{TEST}: 420 lines, fewer than the 439 listed: lower its entry"])

    def test_q5_allowed_file_within_the_target_needs_its_entry_removed(self):
        found = check_file_length.find_problems({TEST: 300}, {TEST: (439, "test file")})
        self.assertEqual(found, [f"{TEST}: 300 lines, within the target: remove its entry"])

    def test_q5_allowed_missing_file_needs_its_entry_removed(self):
        found = check_file_length.find_problems({}, {TEST: (439, "test file")})
        self.assertEqual(found, [f"{TEST}: listed but missing: remove its entry"])

    def test_q5_compiler_source_file_may_not_be_allowed(self):
        found = check_file_length.find_problems({SOURCE: 450}, {SOURCE: (450, "too long")})
        self.assertEqual(found, [f"{SOURCE}: only test files and conformance-runner files may be allowed over 400 lines"])

    def test_q5_test_files_are_recognized(self):
        for path in ["crates/a/tests/b.rs", "crates/a/src/tests.rs", "crates/a/src/b_tests.rs"]:
            self.assertTrue(check_file_length.is_test_file(path), path)
        self.assertFalse(check_file_length.is_test_file("crates/a/src/contests.rs"))

if __name__ == "__main__":
    unittest.main()
