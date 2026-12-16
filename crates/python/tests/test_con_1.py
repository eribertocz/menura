"""CON-1: a query or security context that repeats a member name gives the reader's code for a
document that is not valid JSON, as the CLI and the MCP server give it."""

import json
import unittest

from support import QUERY, analyst, slice_handle

QUERY_WITH_TIME_ZONE_TWICE = """{"contract": "menura.query", "contract_version": "1.1.0",
    "time_zone": "UTC", "time_zone": "Europe/Madrid",
    "query": {"dimensions": ["sales.region"]}}"""

CONTEXT_WITH_ROLES_TWICE = """{"contract": "menura.security_context",
    "contract_version": "1.1.0", "subject": "user-1", "roles": ["guest"], "roles": ["analyst"],
    "attributes": {}}"""


def first_error(result):
    """The first diagnostic of a compile error result."""
    return json.loads(result.document)["errors"][0]


class Con1(unittest.TestCase):
    def test_con_1_a_query_with_time_zone_twice_is_invalid_query(self):
        result = slice_handle().compile(QUERY_WITH_TIME_ZONE_TWICE, analyst())
        self.assertTrue(result.is_error)
        error = first_error(result)
        self.assertEqual(error["code"], "E_INVALID_QUERY")
        self.assertEqual(error["location"]["pointer"], "")

    def test_con_1_a_security_context_with_roles_twice_is_esec_01(self):
        result = slice_handle().compile(QUERY, CONTEXT_WITH_ROLES_TWICE)
        self.assertTrue(result.is_error)
        error = first_error(result)
        self.assertEqual(error["code"], "ESEC-01")
        self.assertEqual(error["location"]["pointer"], "")


if __name__ == "__main__":
    unittest.main()
