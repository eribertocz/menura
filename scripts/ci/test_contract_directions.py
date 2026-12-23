"""Unit tests of the direction-aware contract change check (CON-6.3, CON-6.4).

Run: python3 -m unittest discover -s scripts/ci -p 'test_contract_*.py'
"""
import copy
import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_contract_changes  # noqa: E402
import output_contract_changes  # noqa: E402

NAME = "compile-error"
SCHEMA_FILE = f"{NAME}.schema.json"
EXAMPLE_FILE = "compile-error.example.json"


def schema(version="1.2.0"):
    """A synthetic closed schema of the compile error contract at the given version."""
    return {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": f"https://menura.invalid/spec/contracts/compile-error/{version}",
        "type": "object",
        "additionalProperties": False,
        "required": ["code", "location"],
        "properties": {
            "code": {"type": "string", "description": "The code."},
            "location": {"$ref": "#/$defs/location"},
            "document": {"enum": ["model", "query"]},
        },
        "$defs": {"location": {"type": ["object", "null"], "properties": {"pointer": {"type": "string"}}}},
    }


def changed(change, version="1.3.0"):
    """A copy of the 1.2.0 schema at `version`, with `change` applied to it."""
    after = copy.deepcopy(schema())
    after["$id"] = f"https://menura.invalid/spec/contracts/compile-error/{version}"
    change(after)
    return after


def problems(after, direction):
    """Run the check of the 1.2.0 schema against `after`, with the contract in `direction`."""
    return check_contract_changes.find_problems(
        {SCHEMA_FILE: json.dumps(schema())},
        {SCHEMA_FILE: json.dumps(after)},
        {EXAMPLE_FILE: "{}"},
        {EXAMPLE_FILE: '{"changed": true}'},
        {},
        {NAME: direction},
    )


def add_optional_member(after):
    after["properties"]["removal"] = {"$ref": "#/$defs/version"}
    after["$defs"]["version"] = {"type": "string", "pattern": "^[0-9]+\\.0\\.0$"}


def add_enumeration_value(after):
    after["properties"]["document"]["enum"].append("catalog_state")


def widen_type(after):
    after["properties"]["code"]["type"] = ["string", "null"]


def add_required_member(after):
    after["properties"]["removal"] = {"type": "string"}
    after["required"].append("removal")


def make_existing_member_required(after):
    after["$defs"]["location"]["required"] = ["pointer"]


def remove_member(after):
    del after["properties"]["document"]


def change_description(after):
    after["properties"]["code"]["description"] = "The stable code of the diagnostic."


def open_object(after):
    del after["additionalProperties"]


class OutputContractTest(unittest.TestCase):
    """CON-6.4: a minor version of an output contract only adds optional members."""

    def test_con_6_4_an_optional_member_with_its_definition_is_minor(self):
        self.assertEqual(problems(changed(add_optional_member), "Out"), [])

    def test_con_6_4_an_annotation_change_is_minor(self):
        self.assertEqual(problems(changed(change_description), "Out"), [])

    def test_con_6_4_an_added_enumeration_value_needs_a_major_bump(self):
        found = problems(changed(add_enumeration_value), "Out")
        self.assertEqual(len(found), 1)
        self.assertIn("needs a major bump", found[0])
        self.assertIn("added to an existing enumeration", found[0])

    def test_con_6_4_an_added_enumeration_value_passes_with_a_major_bump(self):
        self.assertEqual(problems(changed(add_enumeration_value, "2.0.0"), "Out"), [])

    def test_con_6_4_a_widened_type_needs_a_major_bump(self):
        self.assertIn("needs a major bump", problems(changed(widen_type), "Out")[0])

    def test_con_6_4_an_opened_object_needs_a_major_bump(self):
        self.assertIn("needs a major bump", problems(changed(open_object), "Out")[0])

    def test_con_6_4_a_new_required_member_needs_a_major_bump(self):
        self.assertIn("needs a major bump", problems(changed(add_required_member), "Out")[0])

    def test_con_6_4_making_an_existing_member_required_needs_a_major_bump(self):
        self.assertIn("needs a major bump", problems(changed(make_existing_member_required), "Out")[0])

    def test_con_6_4_a_removed_member_needs_a_major_bump(self):
        self.assertIn("needs a major bump", problems(changed(remove_member), "Out")[0])

    def test_con_6_4_the_changes_name_their_location(self):
        before, after = schema(), changed(add_enumeration_value)
        self.assertEqual(
            output_contract_changes.output_changes(before, after),
            ['#/properties/document/enum: value "catalog_state" added to an existing enumeration'],
        )

    def test_con_6_4_the_directions_of_the_repository_make_compiled_plan_an_output(self):
        directions = check_contract_changes.directions_of_tree(check_contract_changes.ROOT)
        self.assertEqual(directions["compiled-plan"], "Out")
        self.assertEqual(directions["query"], "In")


class InputContractTest(unittest.TestCase):
    """CON-6.3: a minor version of an input contract only adds optional members or new values."""

    def test_con_6_3_an_added_enumeration_value_is_minor(self):
        self.assertEqual(problems(changed(add_enumeration_value), "In"), [])

    def test_con_6_3_a_widened_type_is_minor(self):
        self.assertEqual(problems(changed(widen_type), "In"), [])

    def test_con_6_3_an_optional_member_is_minor(self):
        self.assertEqual(problems(changed(add_optional_member), "In"), [])

    def test_con_6_3_a_new_required_member_needs_a_major_bump(self):
        self.assertIn("needs a major bump", problems(changed(add_required_member), "In")[0])

    def test_con_6_3_a_removed_member_needs_a_major_bump(self):
        self.assertIn("needs a major bump", problems(changed(remove_member), "In")[0])

    def test_con_6_3_a_contract_without_a_direction_is_checked_as_an_input(self):
        self.assertEqual(problems(changed(add_enumeration_value), None), [])


if __name__ == "__main__":
    unittest.main()
