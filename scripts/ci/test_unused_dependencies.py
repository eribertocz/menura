"""Unit tests of the unused dependency check. Run: python3 -m unittest discover -s scripts/ci -p 'test_unused_dependencies.py'"""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_unused_dependencies  # noqa: E402

ROOT = pathlib.Path("/workspace/crates/stage")


def metadata(dependencies):
    """A one-crate workspace whose crate declares the given (name, kind, rename) dependencies."""
    return {
        "workspace_members": ["stage-id"],
        "packages": [
            {
                "id": "stage-id",
                "name": "menura-stage",
                "manifest_path": str(ROOT / "Cargo.toml"),
                "dependencies": [{"name": name, "kind": kind, "rename": rename} for name, kind, rename in dependencies],
            },
            {"id": "external-id", "name": "external", "manifest_path": "/elsewhere/Cargo.toml", "dependencies": []},
        ],
    }


def unused(dependencies, sources):
    """Run the check with the given {relative path: text} sources instead of the file system."""
    files = {ROOT / path: text for path, text in sources.items()}
    original = check_unused_dependencies.rust_files

    def rust_files(root, kind):
        allowed = [path for path in files if kind == "dev" or path.parts[len(ROOT.parts)] in ("src", "build.rs")]
        return sorted(allowed)

    check_unused_dependencies.rust_files = rust_files
    try:
        return check_unused_dependencies.find_unused(metadata(dependencies), read=lambda path: files[path])
    finally:
        check_unused_dependencies.rust_files = original


class UnusedDependenciesTest(unittest.TestCase):
    """A1, S6-S8."""

    def test_a1_used_dependency_passes(self):
        self.assertEqual(unused([("menura-model", None, None)], {"src/lib.rs": "use menura_model::Model;"}), [])

    def test_a1_unused_dependency_fails(self):
        found = unused([("menura-security", None, None)], {"src/lib.rs": "use menura_model::Model;"})
        self.assertEqual(found, ["`menura-stage` declares the normal dependency `menura-security` but never uses it"])

    def test_a1_name_must_be_a_whole_word(self):
        found = unused([("menura-model", None, None)], {"src/lib.rs": "use menura_model_extra::Model;"})
        self.assertEqual(len(found), 1, found)

    def test_a1_renamed_dependency_is_found_by_its_rename(self):
        self.assertEqual(unused([("menura-model", None, "model")], {"src/lib.rs": "use model::Model;"}), [])

    def test_a1_normal_dependency_used_only_in_tests_fails(self):
        found = unused([("serde_json", None, None)], {"src/lib.rs": "", "tests/case.rs": "serde_json::json!({});"})
        self.assertEqual(found, ["`menura-stage` declares the normal dependency `serde_json` but never uses it"])

    def test_a1_dev_dependency_used_in_tests_passes(self):
        self.assertEqual(unused([("serde_json", "dev", None)], {"tests/case.rs": "serde_json::json!({});"}), [])

    def test_a1_build_dependency_used_in_build_script_passes(self):
        self.assertEqual(unused([("cc", "build", None)], {"build.rs": "cc::Build::new();"}), [])

    def test_a1_allowed_pair_is_skipped(self):
        check_unused_dependencies.ALLOWED[("menura-stage", "jiff-tzdb")] = "bundled data"
        try:
            self.assertEqual(unused([("jiff-tzdb", None, None)], {"src/lib.rs": ""}), [])
        finally:
            del check_unused_dependencies.ALLOWED[("menura-stage", "jiff-tzdb")]

    def test_a1_rust_files_of_a_normal_dependency_are_sources_and_build_script(self):
        root = pathlib.Path(__file__).resolve().parent.parent.parent / "crates" / "core"
        files = check_unused_dependencies.rust_files(root, None)
        self.assertTrue(files)
        self.assertTrue(all("src" in path.relative_to(root).parts[:1] or path.name == "build.rs" for path in files))


if __name__ == "__main__":
    unittest.main()
