"""Unit tests of the contract change check. Run: python3 -m unittest discover -s scripts/ci -p 'test_contract_changes.py'"""
import copy
import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_contract_changes  # noqa: E402

SCHEMA_FILE = "query.schema.json"
EXAMPLE_FILE = "query.json-form.example.json"


def schema(version, properties=None, required=None):
    """Build a synthetic closed schema of the query contract at the given version."""
    return {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": f"https://menura.invalid/spec/contracts/query/{version}",
        "type": "object",
        "additionalProperties": False,
        "required": required if required is not None else ["contract_version"],
        "properties": properties
        if properties is not None
        else {"contract_version": {"type": "string"}, "limit": {"type": ["integer", "null"]}},
    }


def problems(before, after, example_changed=True):
    """Run the check on one schema, with its example changed or not."""
    head_example = '{"changed": true}' if example_changed else "{}"
    return check_contract_changes.find_problems(
        {SCHEMA_FILE: json.dumps(before)},
        {SCHEMA_FILE: json.dumps(after)},
        {EXAMPLE_FILE: "{}"},
        {EXAMPLE_FILE: head_example},
    )


def bumped(before, version="1.2.0"):
    """Return a copy of a schema with its version replaced, for a change that is applied next."""
    after = copy.deepcopy(before)
    after["$id"] = f"https://menura.invalid/spec/contracts/query/{version}"
    return after


def problems_with_documents(before, after, examples=None, corpus=None):
    """Run the check on one schema with base examples and a base corpus, with an example changed."""
    base_examples = {EXAMPLE_FILE: "{}", **(examples or {})}
    return check_contract_changes.find_problems(
        {SCHEMA_FILE: json.dumps(before)},
        {SCHEMA_FILE: json.dumps(after)},
        base_examples,
        {**base_examples, EXAMPLE_FILE: '{"changed": true}'},
        corpus or {},
    )


class ContractChangesTest(unittest.TestCase):
    """A3, A5, CON-3."""

    def test_a5_unchanged_schema_passes_without_bump_or_example(self):
        self.assertEqual(problems(schema("1.1.0"), schema("1.1.0"), example_changed=False), [])

    def test_a5_missing_bump_fails(self):
        after = schema("1.1.0")
        after["properties"]["offset"] = {"type": "integer"}
        self.assertEqual(len(problems(schema("1.1.0"), after)), 1)
        self.assertIn("at least a minor bump", problems(schema("1.1.0"), after)[0])

    def test_a5_patch_bump_on_additive_change_fails(self):
        after = schema("1.1.1")
        after["properties"]["offset"] = {"type": "integer"}
        self.assertIn("at least a minor bump", problems(schema("1.1.0"), after)[0])

    def test_con3_minor_bump_on_additive_optional_change_passes(self):
        after = schema("1.2.0")
        after["properties"]["offset"] = {"type": "integer"}
        self.assertEqual(problems(schema("1.1.0"), after), [])

    def test_con3_minor_bump_on_removed_member_fails(self):
        after = schema("1.2.0", properties={"contract_version": {"type": "string"}})
        self.assertIn("major bump", problems(schema("1.1.0"), after)[0])
        self.assertIn("member limit removed", problems(schema("1.1.0"), after)[0])

    def test_con3_minor_bump_on_narrowed_type_fails(self):
        after = schema("1.2.0")
        after["properties"]["limit"] = {"type": "integer"}
        self.assertIn("type narrowed", problems(schema("1.1.0"), after)[0])

    def test_con3_minor_bump_on_new_required_member_fails(self):
        after = schema("1.2.0", required=["contract_version", "limit"])
        self.assertIn("new required member limit", problems(schema("1.1.0"), after)[0])

    def test_con3_major_bump_on_breaking_change_passes(self):
        after = schema("2.0.0", required=["contract_version", "limit"])
        self.assertEqual(problems(schema("1.1.0"), after), [])

    def test_con3_breaking_change_in_nested_definition_is_found(self):
        before = schema("1.1.0")
        before["$defs"] = {"item": {"type": "object", "properties": {"name": {"type": "string"}}}}
        after = copy.deepcopy(before)
        after["$id"] = "https://menura.invalid/spec/contracts/query/1.2.0"
        after["$defs"]["item"]["properties"] = {}
        self.assertIn("#/$defs/item: member name removed", problems(before, after)[0])

    def test_con3_widened_type_is_not_breaking(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"type": "integer"}
        self.assertEqual(problems(before, schema("1.2.0")), [])

    def test_a5_changed_schema_with_unchanged_example_fails(self):
        after = schema("1.2.0")
        after["properties"]["offset"] = {"type": "integer"}
        self.assertEqual(
            problems(schema("1.1.0"), after, example_changed=False),
            ["query: schema changed but no example of this contract changed"],
        )

    def test_a5_new_schema_needs_an_example(self):
        result = check_contract_changes.find_problems({}, {SCHEMA_FILE: json.dumps(schema("1.0.0"))}, {}, {})
        self.assertEqual(result, ["query: schema changed but no example of this contract changed"])

    def test_a3_invalid_schema_fails(self):
        after = schema("1.1.0")
        after["type"] = "no-such-type"
        self.assertIn("not a valid JSON Schema", problems(schema("1.1.0"), after)[0])

    def test_a3_unparsable_schema_fails(self):
        result = check_contract_changes.find_problems({}, {SCHEMA_FILE: "{"}, {}, {})
        self.assertIn("not a valid JSON Schema", result[0])

    def test_a5_missing_version_in_id_fails(self):
        after = schema("1.2.0")
        after["$id"] = "https://menura.invalid/spec/contracts/query"
        after["properties"]["offset"] = {"type": "integer"}
        self.assertIn("does not end with", problems(schema("1.1.0"), after)[0])


    def test_a5_deleted_schema_is_major(self):
        result = check_contract_changes.find_problems({SCHEMA_FILE: json.dumps(schema("1.1.0"))}, {}, {}, {})
        self.assertEqual(result, ["query: schema deleted, a major change"])

    def assert_major(self, before, after, expected):
        """Assert that a minor bump of the change fails as breaking, with the expected detail."""
        result = problems(before, after)
        self.assertEqual(len(result), 1, result)
        self.assertIn("major bump", result[0])
        self.assertIn(expected, result[0])

    def test_con3_removed_enum_value_is_major(self):
        before = schema("1.1.0")
        before["properties"]["kind"] = {"enum": ["a", "b"]}
        after = bumped(before)
        after["properties"]["kind"]["enum"] = ["a"]
        self.assert_major(before, after, "#/properties/kind: enum narrowed")

    def test_con3_added_enum_is_major(self):
        before = schema("1.1.0")
        before["properties"]["kind"] = {"type": "string"}
        after = bumped(before)
        after["properties"]["kind"]["enum"] = ["a"]
        self.assert_major(before, after, "#/properties/kind: enum narrowed")

    def test_con3_added_enum_value_is_minor(self):
        before = schema("1.1.0")
        before["properties"]["kind"] = {"enum": ["a"]}
        after = bumped(before)
        after["properties"]["kind"]["enum"] = ["a", "b"]
        self.assertEqual(problems(before, after), [])

    def test_con3_changed_const_is_major(self):
        before = schema("1.1.0")
        before["properties"]["kind"] = {"const": "a"}
        after = bumped(before)
        after["properties"]["kind"]["const"] = "b"
        self.assert_major(before, after, "#/properties/kind: const narrowed")

    def test_con3_const_widened_to_enum_is_minor(self):
        before = schema("1.1.0")
        before["properties"]["kind"] = {"const": "a"}
        after = bumped(before)
        after["properties"]["kind"] = {"enum": ["a", "b"]}
        self.assertEqual(problems(before, after), [])

    def test_con3_raised_minimum_is_major(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"type": "integer", "minimum": 0}
        after = bumped(before)
        after["properties"]["limit"]["minimum"] = 1
        self.assert_major(before, after, "#/properties/limit: minimum raised from 0 to 1")

    def test_con3_added_min_length_is_major(self):
        before = schema("1.1.0")
        before["properties"]["contract_version"] = {"type": "string"}
        after = bumped(before)
        after["properties"]["contract_version"]["minLength"] = 1
        self.assert_major(before, after, "#/properties/contract_version: minLength added")

    def test_con3_lowered_maximum_is_major(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"type": "integer", "maximum": 10}
        after = bumped(before)
        after["properties"]["limit"]["maximum"] = 5
        self.assert_major(before, after, "#/properties/limit: maximum lowered from 10 to 5")

    def test_con3_lowered_minimum_is_minor(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"type": "integer", "minimum": 1}
        after = bumped(before)
        after["properties"]["limit"]["minimum"] = 0
        self.assertEqual(problems(before, after), [])

    def test_con3_changed_pattern_is_major(self):
        before = schema("1.1.0")
        before["properties"]["contract_version"] = {"type": "string", "pattern": "^[0-9.]+$"}
        after = bumped(before)
        after["properties"]["contract_version"]["pattern"] = "^[0-9]+[.][0-9]+[.][0-9]+$"
        self.assert_major(before, after, "#/properties/contract_version: pattern changed")

    def test_con3_added_format_is_major(self):
        before = schema("1.1.0")
        before["properties"]["contract_version"] = {"type": "string"}
        after = bumped(before)
        after["properties"]["contract_version"]["format"] = "date-time"
        self.assert_major(before, after, "#/properties/contract_version: format added")

    def test_con3_closed_additional_properties_is_major(self):
        before = schema("1.1.0")
        before["properties"]["options"] = {"type": "object"}
        after = bumped(before)
        after["properties"]["options"]["additionalProperties"] = False
        self.assert_major(before, after, "#/properties/options/additionalProperties: now rejects every value")

    def test_con3_narrowed_additional_properties_schema_is_major(self):
        before = schema("1.1.0")
        before["properties"]["options"] = {"type": "object", "additionalProperties": {"type": ["string", "null"]}}
        after = bumped(before)
        after["properties"]["options"]["additionalProperties"] = {"type": "string"}
        self.assert_major(before, after, "#/properties/options/additionalProperties: type narrowed")

    def test_con3_removed_any_of_branch_is_major(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"anyOf": [{"type": "integer"}, {"type": "null"}]}
        after = bumped(before)
        after["properties"]["limit"]["anyOf"] = [{"type": "integer"}]
        self.assert_major(before, after, "#/properties/limit/anyOf: branch removed")

    def test_con3_removed_one_of_branch_is_major(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"oneOf": [{"type": "integer"}, {"type": "null"}]}
        after = bumped(before)
        after["properties"]["limit"]["oneOf"] = [{"type": "null"}]
        self.assert_major(before, after, "#/properties/limit/oneOf: branch removed")

    def test_con3_added_any_of_branch_is_minor(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"anyOf": [{"type": "integer"}]}
        after = bumped(before)
        after["properties"]["limit"]["anyOf"] = [{"type": "null"}, {"type": "integer"}]
        self.assertEqual(problems(before, after), [])

    def test_con3_new_type_is_major(self):
        before = schema("1.1.0")
        before["properties"]["limit"] = {"description": "Any value."}
        after = bumped(before)
        after["properties"]["limit"]["type"] = "integer"
        self.assert_major(before, after, "#/properties/limit: type integer added")

    def test_con3_retargeted_ref_is_resolved(self):
        before = schema("1.1.0")
        before["$defs"] = {"loose": {"type": ["integer", "null"]}, "strict": {"type": "integer"}}
        before["properties"]["limit"] = {"$ref": "#/$defs/loose"}
        after = bumped(before)
        after["properties"]["limit"] = {"$ref": "#/$defs/strict"}
        self.assert_major(before, after, "#/properties/limit: type narrowed")

    def test_con3_narrowing_behind_a_ref_is_found(self):
        before = schema("1.1.0")
        before["$defs"] = {"count": {"type": "integer"}}
        before["properties"]["limit"] = {"$ref": "#/$defs/count"}
        after = bumped(before)
        after["$defs"]["count"]["minimum"] = 1
        self.assert_major(before, after, "#/properties/limit: minimum added")

    def test_con3_recursive_ref_terminates(self):
        before = schema("1.1.0")
        before["$defs"] = {"node": {"type": "object", "properties": {"child": {"$ref": "#/$defs/node"}}}}
        before["properties"]["tree"] = {"$ref": "#/$defs/node"}
        after = bumped(before)
        after["$defs"]["node"]["properties"]["name"] = {"type": "string"}
        self.assertEqual(problems(before, after), [])

    def test_con3_base_example_rejected_by_head_is_major(self):
        before = schema("1.1.0", properties={"contract_version": {"type": "string"}})
        before["additionalProperties"] = True
        after = bumped(before)
        after["properties"]["limit"] = {"type": "string"}
        examples = {"query.sql-form.example.json": json.dumps({"contract_version": "1.1.0", "limit": 3})}
        result = problems_with_documents(before, after, examples=examples)
        self.assertEqual(len(result), 1, result)
        self.assertIn("major bump", result[0])
        self.assertIn("base example query.sql-form.example.json no longer validates", result[0])

    def test_con3_valid_corpus_document_rejected_by_head_is_major(self):
        before = schema("1.1.0", properties={"contract_version": {"type": "string"}})
        before["additionalProperties"] = True
        after = bumped(before)
        after["properties"]["limit"] = {"type": "integer", "minimum": 0}
        examples = {"query.sql-form.example.json": json.dumps({"contract_version": "1.1.0", "limit": 1})}
        corpus = {
            "query.corpus.json": json.dumps(
                {
                    "schema": "query",
                    "example": "query.sql-form.example.json",
                    "cases": [
                        {"name": "limit as text", "valid": True, "patch": [{"op": "replace", "path": "/limit", "value": "five"}]},
                        {"name": "no limit", "valid": True, "patch": [{"op": "remove", "path": "/limit"}]},
                        {"name": "no version", "valid": False, "patch": [{"op": "remove", "path": "/contract_version"}]},
                    ],
                }
            )
        }
        result = problems_with_documents(before, after, examples=examples, corpus=corpus)
        self.assertEqual(len(result), 1, result)
        self.assertIn("corpus case 'limit as text' of query.corpus.json no longer validates", result[0])

    def test_con3_unchanged_documents_pass_with_minor_bump(self):
        before = schema("1.1.0")
        after = bumped(before)
        after["properties"]["offset"] = {"type": "integer"}
        examples = {"query.sql-form.example.json": json.dumps({"contract_version": "1.1.0", "limit": 3})}
        self.assertEqual(problems_with_documents(before, after, examples=examples), [])


if __name__ == "__main__":
    unittest.main()
