"""Tests of scripts/ci/generated_inputs.py (CI-7.4, T11, T12)."""
import datetime
import os
import pathlib
import tempfile
import unittest

import generated_inputs as subject


class GeneratedInputsTest(unittest.TestCase):
    def test_t9_the_scheduled_seed_is_the_utc_date(self):
        self.assertEqual(subject.date_seed(datetime.date(2026, 12, 22)), 20261222)

    def test_t11_a_run_starts_from_the_seeds_with_its_seed_and_runs_fixed(self):
        command = subject.fuzz_command("model", 7, "work", "artifacts")
        self.assertEqual(command[:3], ["cargo", f"+{subject.FUZZ_TOOLCHAIN}", "fuzz"])
        separator = command.index("--")
        corpora = command[separator - 3:separator]
        self.assertEqual(corpora[0], "work")
        self.assertTrue(corpora[1].endswith(os.path.join("fuzz-seeds", "model")))
        self.assertTrue(corpora[2].endswith(os.path.join("regressions", "model")))
        self.assertIn("-seed=7", command)
        self.assertIn(f"-runs={subject.RUNS['model']}", command)
        self.assertIn("-rss_limit_mb=2048", command)
        self.assertIn("-timeout=10", command)

    def test_t11_every_target_has_its_runs(self):
        self.assertEqual(
            sorted(subject.RUNS),
            ["catalog", "model", "query-json", "query-sql", "security-context"],
        )

    def test_t12_a_returned_internal_error_is_named_and_anything_else_is_an_abort(self):
        self.assertEqual(subject.first_error("panicked: E_INTERNAL from `compile`"), "E_INTERNAL")
        self.assertEqual(subject.first_error("ERROR: libFuzzer: out-of-memory"), "abort")

    def test_ci_7_4_the_minimized_input_is_preferred(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = pathlib.Path(directory)
            self.assertIsNone(subject.failing_input(folder))
            (folder / "crash-1").write_bytes(b"long input")
            self.assertEqual(subject.failing_input(folder).name, "crash-1")
            (folder / "minimized-from-1").write_bytes(b"x")
            self.assertEqual(subject.failing_input(folder).name, "minimized-from-1")

    def test_ci_7_4_a_failure_line_names_no_input(self):
        line = subject.failure_line("fuzz target model", 20261222, "abc", "input sha256 00", "abort")
        self.assertEqual(
            line,
            "generated-inputs: fuzz target model failed; seed 20261222; commit abc; "
            "input sha256 00; first error: abort",
        )

    def test_ci_7_4_property_findings_keep_only_property_input_set_and_code(self):
        output = (
            "T6 fails on seed 5, input set 17: rows: the rows differ\n"
            "T6, T7: 0 corpus entries replayed, 4096 input sets of seed 5; 1 failures\n"
        )
        self.assertEqual(
            subject.property_failures(output, 5, "abc"),
            ["generated-inputs: T6 failed; seed 5; commit abc; seed 5, input set 17; first error: rows"],
        )

    def test_cs_4_7_differential_findings_keep_only_input_set_and_code(self):
        output = (
            "CS-4.7 seed 5 input set 9 on ClickHouse: rows: the rows differ from the oracle's\n"
            "CS-4.7: 4096 input sets of seed 5 on DuckDB and ClickHouse; 1 divergences\n"
        )
        self.assertEqual(
            subject.differential_failures(output, 5, "abc"),
            ["generated-inputs: CS-4.7 failed; seed 5; commit abc; input set 9 on ClickHouse; "
             "first error: rows"],
        )

    def test_cs_4_7_the_differential_run_uses_clickhouse_only_when_a_server_is_named(self):
        self.assertNotIn("--clickhouse", subject.differential_command(5, "4096", None))
        self.assertEqual(
            subject.differential_command(5, "4096", "http://localhost:8123")[-2:],
            ["--clickhouse", "http://localhost:8123"],
        )

    def test_ci_7_4_determinism_differences_name_the_input_sets(self):
        output = (
            "case generated seed 5 input set 3: `compile`: run 2 differs from run 1: line 4\n"
            "10 calls in two processes; 1 differences\n"
        )
        self.assertEqual(
            subject.determinism_failures(output, 5, "abc"),
            ["generated-inputs: T8 failed; seed 5; commit abc; input set 3; first error: differences"],
        )


if __name__ == "__main__":
    unittest.main()
