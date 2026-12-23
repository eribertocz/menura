"""Consumer schemas of the output contracts (spec/contracts/README.md CON-6.4).

A consumer schema is an output contract's schema with every `"additionalProperties": false`
removed and `/consumer` appended to its `$id`, so that a consumer that validates with it accepts
the members a later minor version adds. It is written as `<name>.consumer.schema.json` beside
`<name>.schema.json`. The direction of each contract is read from the contract table of
spec/contracts/README.md, never from a copy of it.

Usage: python3 scripts/ci/consumer_schemas.py TREE OUTPUT-DIRECTORY
Writes the consumer schema of every output contract of the tree at TREE into OUTPUT-DIRECTORY.
Exit status: 0 on success, 1 when the tree has no output contract.
"""
import json
import pathlib
import re
import sys

SCHEMA_DIRECTORY = pathlib.Path("spec/contracts/schemas")
CONTRACTS_README = pathlib.Path("spec/contracts/README.md")
SCHEMA_SUFFIX = ".schema.json"
CONSUMER_SUFFIX = ".consumer.schema.json"
OUTPUT, INPUT = "Out", "In"
TABLE_ROW = re.compile(r"^\|[^|]*\|\s*`menura\.([a-z_]+)`\s*\|\s*(In|Out)\s*\|")


def contract_directions(readme_text):
    """Return {schema name: "In" or "Out"} from the contract table of the contracts README.

    The schema name is the contract value without `menura.`, with `-` for `_`
    (`menura.compiled_plan` is `compiled-plan`). Rows without a `menura.` value, such as the
    semantic model, have no schema and are left out.
    """
    directions = {}
    for line in readme_text.splitlines():
        match = TABLE_ROW.match(line.strip())
        if match:
            directions[match.group(1).replace("_", "-")] = match.group(2)
    return directions


def directions_of_tree(root):
    """Return the contract directions of the tree at `root`; empty when it has no contracts README."""
    readme = root / CONTRACTS_README
    return contract_directions(readme.read_text(encoding="utf-8")) if readme.is_file() else {}


def without_closed_objects(node):
    """Return a copy of a JSON value with every `"additionalProperties": false` member removed."""
    if isinstance(node, dict):
        return {
            key: without_closed_objects(value)
            for key, value in node.items()
            if not (key == "additionalProperties" and value is False)
        }
    if isinstance(node, list):
        return [without_closed_objects(value) for value in node]
    return node


def consumer_schema(schema):
    """Return the consumer schema of an output contract's schema (CON-6.4)."""
    consumer = without_closed_objects(schema)
    if isinstance(consumer.get("$id"), str):
        consumer["$id"] = consumer["$id"] + "/consumer"
    return consumer


def schema_text(schema):
    """Write a schema as the repository writes JSON: two spaces of indentation and a final line feed."""
    return json.dumps(schema, indent=2, ensure_ascii=False) + "\n"


def consumer_schemas(root):
    """Return {consumer schema file name: content bytes} for every output contract of the tree at `root`."""
    schemas = {}
    for name, direction in sorted(directions_of_tree(root).items()):
        path = root / SCHEMA_DIRECTORY / f"{name}{SCHEMA_SUFFIX}"
        if direction == OUTPUT and path.is_file():
            schema = json.loads(path.read_text(encoding="utf-8"))
            schemas[f"{name}{CONSUMER_SUFFIX}"] = schema_text(consumer_schema(schema)).encode("utf-8")
    return schemas


def main(arguments):
    if len(arguments) != 2:
        print(__doc__)
        return 2
    schemas = consumer_schemas(pathlib.Path(arguments[0]))
    if not schemas:
        print("no output contract schema in the tree", file=sys.stderr)
        return 1
    output = pathlib.Path(arguments[1])
    output.mkdir(parents=True, exist_ok=True)
    for name, content in schemas.items():
        (output / name).write_bytes(content)
    print(f"wrote {len(schemas)} consumer schemas: {', '.join(schemas)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
