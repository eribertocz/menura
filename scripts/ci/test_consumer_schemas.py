"""Unit tests of the consumer schemas (CON-6.4). Run: python3 -m unittest discover scripts/ci

Needs `jsonschema` (scripts/ci/requirements/checks.txt): the `contracts` job runs it.
"""
import copy
import json
import pathlib
import sys
import tempfile
import unittest

import jsonschema

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import consumer_schemas  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUTPUT_CONTRACTS = [
    "audit-record",
    "compile-error",
    "compiled-plan",
    "integrity-checks",
    "migration-report",
    "model-dependencies",
    "model-description",
    "model-diff",
]
INPUT_CONTRACTS = ["catalog-schema", "catalog-state", "query", "security-context"]


def read_json(relative_path):
    return json.loads((ROOT / relative_path).read_text(encoding="utf-8"))


def validator(schema):
    return jsonschema.Draft202012Validator(schema, format_checker=jsonschema.FormatChecker())


def plan_of_1_5_0_with_unknown_members():
    """The compiled plan example written at contract version 1.5.0, with unknown members.

    Compiled plan 1.6.0 only adds the optional `removal` of a diagnostic, which the example does
    not use, so the example at version 1.5.0 is the current one with its version changed.
    """
    plan = read_json("spec/contracts/examples/compiled-plan.example.json")
    plan["contract_version"] = "1.5.0"
    plan["added_by_a_later_minor_version"] = {"any": ["value"]}
    plan["result_schema"][0]["added_by_a_later_minor_version"] = True
    return plan


class ContractDirectionsTest(unittest.TestCase):
    """CON-6.4: the direction of each contract comes from the contract table."""

    def test_con_6_4_directions_come_from_the_contract_table(self):
        directions = consumer_schemas.directions_of_tree(ROOT)
        self.assertEqual(sorted(name for name, way in directions.items() if way == "Out"), OUTPUT_CONTRACTS)
        self.assertEqual(sorted(name for name, way in directions.items() if way == "In"), INPUT_CONTRACTS)

    def test_con_6_4_a_row_without_a_menura_contract_has_no_direction(self):
        table = "| Semantic model | Apache Ossie document | In | [model.md](model.md) |\n"
        table += "| Model diff | `menura.model_diff` | Out | [x.md](x.md) |\n"
        self.assertEqual(consumer_schemas.contract_directions(table), {"model-diff": "Out"})


class ConsumerSchemaTest(unittest.TestCase):
    """CON-6.4: the consumer schema of every output contract."""

    def test_con_6_4_removes_every_closed_object_and_appends_consumer_to_the_id(self):
        schema = {
            "$id": "https://example.org/contracts/thing/1.2.0",
            "type": "object",
            "additionalProperties": False,
            "properties": {
                "open": {"type": "object", "additionalProperties": {"type": "string"}},
                "items": {"type": "array", "items": {"type": "object", "additionalProperties": False}},
            },
            "$defs": {"closed": {"additionalProperties": False, "required": ["a"]}},
        }
        expected = {
            "$id": "https://example.org/contracts/thing/1.2.0/consumer",
            "type": "object",
            "properties": {
                "open": {"type": "object", "additionalProperties": {"type": "string"}},
                "items": {"type": "array", "items": {"type": "object"}},
            },
            "$defs": {"closed": {"required": ["a"]}},
        }
        original = copy.deepcopy(schema)
        self.assertEqual(consumer_schemas.consumer_schema(schema), expected)
        self.assertEqual(schema, original)

    def test_con_6_4_every_output_contract_has_a_consumer_schema_and_no_input_contract_has_one(self):
        schemas = consumer_schemas.consumer_schemas(ROOT)
        self.assertEqual(sorted(schemas), [f"{name}.consumer.schema.json" for name in OUTPUT_CONTRACTS])
        for name, content in schemas.items():
            schema = json.loads(content)
            jsonschema.Draft202012Validator.check_schema(schema)
            self.assertNotIn('"additionalProperties": false', content.decode("utf-8"), name)
            self.assertTrue(schema["$id"].endswith("/consumer"), name)

    def test_con_6_4_an_unknown_member_validates_against_the_consumer_schema_and_fails_the_producer_schema(self):
        producer = read_json("spec/contracts/schemas/compiled-plan.schema.json")
        consumer = json.loads(consumer_schemas.consumer_schemas(ROOT)["compiled-plan.consumer.schema.json"])
        plan = plan_of_1_5_0_with_unknown_members()
        self.assertEqual(list(validator(consumer).iter_errors(plan)), [])
        self.assertFalse(validator(producer).is_valid(plan))

    def test_con_6_4_the_consumer_schema_still_rejects_a_wrong_known_member(self):
        consumer = json.loads(consumer_schemas.consumer_schemas(ROOT)["compiled-plan.consumer.schema.json"])
        plan = plan_of_1_5_0_with_unknown_members()
        plan["sql"] = 42
        self.assertFalse(validator(consumer).is_valid(plan))

    def test_con_6_4_writes_the_consumer_schemas_of_a_tree(self):
        with tempfile.TemporaryDirectory() as directory:
            self.assertEqual(consumer_schemas.main([str(ROOT), directory]), 0)
            written = sorted(path.name for path in pathlib.Path(directory).iterdir())
        self.assertEqual(written, [f"{name}.consumer.schema.json" for name in OUTPUT_CONTRACTS])

    def test_con_6_4_a_tree_without_output_contracts_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            self.assertEqual(consumer_schemas.main([directory, str(pathlib.Path(directory) / "out")]), 1)


if __name__ == "__main__":
    unittest.main()
