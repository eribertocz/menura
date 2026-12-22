"""Tests of scripts/ci/capture_compatibility.py (CS-6.1)."""
import hashlib
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from capture_compatibility import DocumentStore, capture, captured_call, write_capture  # noqa: E402


def sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def manifest_call(case="a-001", expected=None, arguments=None):
    return {
        "case": case,
        "command": "compile",
        "arguments": arguments if arguments is not None else {
            "model": {"path": "models/a/model.yaml"},
            "query": {"text": "{\"select\": []}"},
            "options": {"options": {"audit": True}},
        },
        "expected": expected if expected is not None else {
            "document": "{\"contract\": \"menura.compiled_plan\"}",
            "is_error": False,
            "audit_record": "{\"contract\": \"menura.audit_record\"}",
        },
    }


class CaptureTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.tree = pathlib.Path(directory.name)
        (self.tree / "models" / "a").mkdir(parents=True)
        (self.tree / "models" / "a" / "model.yaml").write_text("semantic_model: []\n", encoding="utf-8")

    def test_cs_6_1_a_call_keeps_its_arguments_in_order_by_digest(self):
        store = DocumentStore()
        call = captured_call(manifest_call(), store, self.tree)
        self.assertEqual(
            call["arguments"],
            [
                ["model", {"document": sha("semantic_model: []\n")}],
                ["query", {"document": sha("{\"select\": []}")}],
                ["options", {"options": {"audit": True}}],
            ],
        )
        self.assertEqual(store.documents[sha("semantic_model: []\n")], b"semantic_model: []\n")

    def test_cs_6_1_the_output_and_audit_record_are_stored_by_digest(self):
        store = DocumentStore()
        output = captured_call(manifest_call(), store, self.tree)["output"]
        self.assertEqual(output["document"], sha("{\"contract\": \"menura.compiled_plan\"}"))
        self.assertEqual(output["audit_record"], sha("{\"contract\": \"menura.audit_record\"}"))
        self.assertFalse(output["is_error"])

    def test_cs_6_1_a_call_without_audit_record_has_null(self):
        expected = {"document": "{}", "is_error": True}
        output = captured_call(manifest_call(expected=expected), DocumentStore(), self.tree)["output"]
        self.assertIsNone(output["audit_record"])
        self.assertTrue(output["is_error"])

    def test_cs_6_1_a_usage_error_is_left_out(self):
        manifest = {"calls": [manifest_call(), manifest_call("b-001", {"usage_error": "unknown option"})]}
        calls, _ = capture(manifest, self.tree, "1.6.2", "v1.6.2")
        self.assertEqual([call["case"] for call in calls["calls"]], ["a-001"])
        self.assertEqual((calls["version"], calls["tag"]), ("1.6.2", "v1.6.2"))

    def test_cs_6_1_a_document_is_stored_once(self):
        manifest = {"calls": [manifest_call(), manifest_call("b-001")]}
        _, store = capture(manifest, self.tree, "1.6.2", "v1.6.2")
        self.assertEqual(len(store.documents), 4)

    def test_cs_6_1_the_capture_is_written_with_the_schemas_of_the_tag(self):
        schemas = self.tree / "spec" / "contracts" / "schemas"
        schemas.mkdir(parents=True)
        (schemas / "compiled-plan.schema.json").write_text("{}\n", encoding="utf-8")
        (schemas / "README.md").write_text("not a schema\n", encoding="utf-8")
        calls, store = capture({"calls": [manifest_call()]}, self.tree, "1.6.2", "v1.6.2")
        destination = self.tree / "out" / "1.6.2"
        (destination / "documents").mkdir(parents=True)
        (destination / "stale").write_text("old\n", encoding="utf-8")
        write_capture(destination, calls, store, self.tree)
        self.assertFalse((destination / "stale").exists())
        self.assertEqual(json.loads((destination / "calls.json").read_text(encoding="utf-8")), calls)
        for name, content in store.documents.items():
            self.assertEqual((destination / "documents" / name).read_bytes(), content)
        self.assertEqual(sorted(path.name for path in (destination / "schemas").iterdir()),
                         ["compiled-plan.schema.json"])


if __name__ == "__main__":
    unittest.main()
