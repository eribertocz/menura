"""Check that every changed contract schema has a bumped version and an updated example (A3, A5, CON-3).

Every schema under spec/contracts/schemas/ must be a valid JSON Schema 2020-12 document. A schema
whose content differs from its version at BASE must declare a higher version in its `$id`, by the
rules of architecture section 3.3: a major bump for a breaking change, and at least a minor bump
for any other change. A changed schema must also come with at least one changed example under
spec/contracts/examples/. A schema deleted since BASE is a major change that no bump can carry.

The rules are direction-aware (CON-6.3, CON-6.4), with each contract's direction read from the
contract table of spec/contracts/README.md. For every contract, any narrowing is breaking: a removed member, a new
required member, a narrowed or new `type`, a narrowed `enum` or `const`, a raised lower bound or
lowered upper bound, a new or changed `pattern` or `format`, a closed or narrowed
`additionalProperties`, a removed `anyOf` or `oneOf` branch. Local `$ref` are resolved, so a
retargeted reference is compared by its target. Every base example, and every document the base
corpus declares valid, that validates under the base schema must still validate under the head
schema; one that does not is a breaking change too. For an output contract, a minor version may
only add optional members (and the `$defs` they use): any other change, an enumeration value
added or a type widened included, is breaking too (scripts/ci/output_contract_changes.py). A
contract that the table does not list is checked as an input.

Usage: python3 scripts/ci/check_contract_changes.py BASE
BASE is a commit; the comparison uses the merge base of BASE and HEAD.
"""
import json
import pathlib
import re
import subprocess
import sys

import jsonschema

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from check_contract_corpus import apply  # noqa: E402
from check_examples import PAIRS  # noqa: E402

sys.path.insert(0, str(ROOT / "scripts" / "ci"))

from consumer_schemas import OUTPUT, directions_of_tree  # noqa: E402
from output_contract_changes import output_changes  # noqa: E402

SCHEMAS = "spec/contracts/schemas"
EXAMPLES = "spec/contracts/examples"
CORPUS = "spec/contracts/corpus"
SCHEMA_SUFFIX = ".schema.json"
VERSION_IN_ID = re.compile(r"/(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")

NONE, MINOR, MAJOR = 0, 1, 2


ANNOTATIONS = {"$id", "$schema", "$comment", "$anchor", "title", "description", "examples", "default", "deprecated"}
LOWER_BOUNDS = ("minimum", "exclusiveMinimum", "minLength", "minItems", "minProperties", "minContains")
UPPER_BOUNDS = ("maximum", "exclusiveMaximum", "maxLength", "maxItems", "maxProperties", "maxContains")
EXACT_CONSTRAINTS = ("pattern", "format", "multipleOf", "not", "if", "contains", "$dynamicRef")
SCHEMA_MAPS = ("properties", "patternProperties", "$defs", "dependentSchemas")
SINGLE_SCHEMAS = ("items", "additionalProperties", "unevaluatedProperties", "unevaluatedItems", "propertyNames", "then", "else")
BRANCH_LISTS = ("anyOf", "oneOf")


def canonical(value):
    """Write a JSON value in one canonical text, so that equal values compare equal."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


class Comparison:
    """Two versions of a schema document, compared node by node with local `$ref` resolved."""

    def __init__(self, before_root, after_root):
        self.roots = (before_root, after_root)
        self.changes = []

    def resolve(self, node, root, references):
        """Return the node with booleans normalized and a local `$ref` replaced by its target."""
        if node is True:
            return {}, references
        if not isinstance(node, dict) or not isinstance(node.get("$ref"), str) or not node["$ref"].startswith("#"):
            return node, references
        reference = node["$ref"]
        target = root
        for token in reference[1:].split("/")[1:]:
            token = token.replace("~1", "/").replace("~0", "~")
            target = target.get(token) if isinstance(target, dict) else None
        if target is None or reference in references:
            return node, references
        siblings = {key: value for key, value in node.items() if key != "$ref"}
        resolved, references = self.resolve(target, root, references | {reference})
        if isinstance(resolved, dict) and not set(siblings) & set(resolved):
            return {**resolved, **siblings}, references
        return {"allOf": [resolved, siblings]}, references

    def compare(self, before, after, path, seen=frozenset()):
        """Record every narrowing from the before node to the after node."""
        before, before_references = self.resolve(before, self.roots[0], frozenset())
        after, after_references = self.resolve(after, self.roots[1], frozenset())
        key = (before_references, after_references)
        if (key in seen and any(key)) or before == after or before is False:
            return
        seen = seen | {key}
        if after is False:
            self.changes.append(f"{path}: now rejects every value")
            return
        if not isinstance(before, dict) or not isinstance(after, dict):
            return
        self.compare_values(before, after, path)
        self.compare_bounds(before, after, path)
        self.compare_members(before, after, path, seen)
        self.compare_subschemas(before, after, path, seen)

    def compare_values(self, before, after, path):
        """Record a narrowed or new `type`, `enum` or `const`, and a changed exact constraint."""
        if "type" in after:
            allowed = type_set(after["type"])
            if "type" not in before:
                self.changes.append(f"{path}: type {after['type']} added")
            elif not allowed | ({"integer"} if "number" in allowed else set()) >= type_set(before["type"]):
                self.changes.append(f"{path}: type narrowed from {before['type']} to {after['type']}")
        for keyword in ("enum", "const"):
            old, new = allowed_values(before), allowed_values(after)
            if keyword in after and new is not None and (old is None or not new >= old):
                self.changes.append(f"{path}: {keyword} narrowed")
        for keyword in EXACT_CONSTRAINTS:
            if keyword in after and keyword not in before:
                self.changes.append(f"{path}: {keyword} added")
            elif keyword in after and canonical(before[keyword]) != canonical(after[keyword]):
                self.changes.append(f"{path}: {keyword} changed")
        if after.get("uniqueItems") is True and before.get("uniqueItems") is not True:
            self.changes.append(f"{path}: uniqueItems added")

    def compare_bounds(self, before, after, path):
        """Record a raised lower bound or a lowered upper bound, including a new bound."""
        for keyword in LOWER_BOUNDS + UPPER_BOUNDS:
            if keyword not in after:
                continue
            if keyword not in before:
                self.changes.append(f"{path}: {keyword} added")
            elif keyword in LOWER_BOUNDS and after[keyword] > before[keyword]:
                self.changes.append(f"{path}: {keyword} raised from {before[keyword]} to {after[keyword]}")
            elif keyword in UPPER_BOUNDS and after[keyword] < before[keyword]:
                self.changes.append(f"{path}: {keyword} lowered from {before[keyword]} to {after[keyword]}")

    def compare_members(self, before, after, path, seen):
        """Record removed members, new required members and new dependent requirements."""
        before_properties, after_properties = before.get("properties", {}), after.get("properties", {})
        for name in sorted(set(before_properties) - set(after_properties)):
            self.changes.append(f"{path}: member {name} removed")
        for name in sorted(set(after.get("required", [])) - set(before.get("required", []))):
            self.changes.append(f"{path}: new required member {name}")
        before_dependent = before.get("dependentRequired", {})
        for name, members in sorted(after.get("dependentRequired", {}).items()):
            if not set(members) <= set(before_dependent.get(name, [])):
                self.changes.append(f"{path}: dependentRequired of {name} extended")

    def compare_subschemas(self, before, after, path, seen):
        """Compare the sub-schemas: maps by name, single schemas, `allOf`, branches and `prefixItems`."""
        for keyword in SCHEMA_MAPS:
            old, new = before.get(keyword, {}), after.get(keyword, {})
            for name in sorted(set(old) & set(new)):
                self.compare(old[name], new[name], f"{path}/{keyword}/{name}", seen)
        for keyword in SINGLE_SCHEMAS:
            if keyword in after:
                self.compare(before.get(keyword, True), after[keyword], f"{path}/{keyword}", seen)
        for keyword in BRANCH_LISTS:
            if keyword in after:
                self.compare_branches(before.get(keyword, [True]), after[keyword], f"{path}/{keyword}", seen)
        self.compare_conjunction(before.get("allOf", []), after.get("allOf", []), f"{path}/allOf", seen)
        old_items, new_items = before.get("prefixItems", []), after.get("prefixItems", [])
        for index, new in enumerate(new_items):
            old = old_items[index] if index < len(old_items) else True
            self.compare(old, new, f"{path}/prefixItems/{index}", seen)

    def unmatched(self, before, after):
        """Return the before and after list entries that have no equal entry on the other side."""
        before_texts, after_texts = [canonical(node) for node in before], [canonical(node) for node in after]
        return (
            [node for node, text in zip(before, before_texts) if text not in after_texts],
            [node for node, text in zip(after, after_texts) if text not in before_texts],
        )

    def compare_branches(self, before, after, path, seen):
        """Record a removed `anyOf` or `oneOf` branch, and narrowings of a changed branch."""
        old, new = self.unmatched(before, after)
        for index, (old_branch, new_branch) in enumerate(zip(old, new)):
            self.compare(old_branch, new_branch, f"{path}/{index}", seen)
        if len(old) > len(new):
            self.changes.append(f"{path}: branch removed")

    def compare_conjunction(self, before, after, path, seen):
        """Record narrowings of a changed `allOf` entry and of every new entry."""
        old, new = self.unmatched(before, after)
        for index, new_entry in enumerate(new):
            self.compare(old[index] if index < len(old) else True, new_entry, f"{path}/{index}", seen)


def type_set(value):
    """Return the set of JSON types a `type` keyword allows."""
    return {value} if isinstance(value, str) else set(value)


def allowed_values(node):
    """Return the canonical texts of the values `enum` and `const` allow, or None when they allow any value."""
    values = None
    if "enum" in node:
        values = {canonical(value) for value in node["enum"]}
    if "const" in node:
        values = {canonical(node["const"])} & values if values is not None else {canonical(node["const"])}
    return values


def narrowing_changes(before, after):
    """Return every narrowing from the before schema document to the after one, sorted and without repeats."""
    comparison = Comparison(before, after)
    comparison.compare(before, after, "#")
    return sorted(set(comparison.changes))


def schema_version(schema):
    """Return the (major, minor, patch) version at the end of the schema's `$id`, or None."""
    match = VERSION_IN_ID.search(str(schema.get("$id", "")))
    return tuple(int(part) for part in match.groups()) if match else None


def without_id(schema):
    """Return the schema without its `$id`, so that a version bump alone is not a content change."""
    return {key: value for key, value in schema.items() if key != "$id"}


def validator_for(schema):
    """Return a Draft 2020-12 validator of the schema with the format checker on."""
    return jsonschema.Draft202012Validator(schema, format_checker=jsonschema.FormatChecker())


def base_documents(name, base_examples, base_corpus):
    """Return (label, document) for every base example and valid base corpus document of a contract."""
    documents = []
    for example, schema_name in sorted(PAIRS.items()):
        file_name = f"{example}.example.json"
        if schema_name == name and file_name in base_examples:
            documents.append((f"base example {file_name}", json.loads(base_examples[file_name])))
    for corpus_name, text in sorted(base_corpus.items()):
        corpus = json.loads(text)
        if corpus.get("schema") != name:
            continue
        for case in corpus.get("cases", []):
            example = case.get("example", corpus.get("example"))
            if case.get("valid") and example in base_examples:
                document = apply(json.loads(base_examples[example]), case.get("patch", []))
                documents.append((f"corpus case '{case['name']}' of {corpus_name}", document))
    return documents


def rejected_documents(name, before, after, base_examples, base_corpus):
    """Return a change for every base document valid under the base schema and invalid under the head schema."""
    old, new = validator_for(before), validator_for(after)
    changes = []
    for label, document in base_documents(name, base_examples, base_corpus):
        if old.is_valid(document):
            error = next(new.iter_errors(document), None)
            if error is not None:
                changes.append(f"{label} no longer validates: {error.message}")
    return changes


def breaking_changes(name, before, after, base_examples, base_corpus, direction=None):
    """Return every breaking change between two versions of a schema, by the contract's direction.

    Narrowings and rejected documents for every contract, and for an output contract every change
    that is not an optional member (CON-6.4).
    """
    changes = narrowing_changes(before, after) + rejected_documents(name, before, after, base_examples, base_corpus)
    if direction == OUTPUT:
        changes += [change for change in output_changes(before, after) if change not in changes]
    return changes


def bump_problem(name, before, after, breaking):
    """Return a message when the version of a changed schema is not bumped enough, else None."""
    old, new = schema_version(before), schema_version(after)
    if old is None or new is None:
        return f"{name}: `$id` does not end with a MAJOR.MINOR.PATCH version"
    if breaking and new[0] <= old[0]:
        details = "; ".join(breaking)
        return f"{name}: breaking change needs a major bump over {format_version(old)}, found {format_version(new)} ({details})"
    if new[:2] <= old[:2]:
        return f"{name}: changed schema needs at least a minor bump over {format_version(old)}, found {format_version(new)}"
    return None


def format_version(version):
    """Write a version tuple as MAJOR.MINOR.PATCH."""
    return ".".join(str(part) for part in version)


def examples_of(schema_name, example_names):
    """Return the example file names that belong to the contract of the given schema name."""
    owners = {f"{example}.example.json": schema for example, schema in PAIRS.items()}
    return sorted(name for name in example_names if owners.get(name) == schema_name)


def git(*arguments):
    """Run git in the repository root and return its standard output."""
    return subprocess.run(["git", *arguments], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def files_at(commit, directory):
    """Return {file name: content} for the files of a directory at a commit; empty when it has no such directory."""
    try:
        names = git("ls-tree", "--name-only", f"{commit}:{directory}").split()
    except subprocess.CalledProcessError:
        return {}
    return {name: git("show", f"{commit}:{directory}/{name}") for name in names}


def files_in_tree(directory):
    """Return {file name: content} for the files of a directory in the working tree."""
    return {path.name: path.read_text(encoding="utf-8") for path in sorted((ROOT / directory).iterdir()) if path.is_file()}


def schema_problems(name, before_text, after_text, documents, changed_examples, direction=None):
    """Return the problems of one head schema compared with its base version (None when it is new)."""
    try:
        after = json.loads(after_text)
        jsonschema.Draft202012Validator.check_schema(after)
    except (ValueError, jsonschema.SchemaError) as error:
        return [f"{name}: not a valid JSON Schema 2020-12 document: {error}"]
    problems = []
    if before_text is not None:
        before = json.loads(before_text)
        if without_id(before) == without_id(after):
            return []
        problem = bump_problem(name, before, after, breaking_changes(name, before, after, *documents, direction))
        if problem:
            problems.append(problem)
    if not examples_of(name, changed_examples):
        problems.append(f"{name}: schema changed but no example of this contract changed")
    return problems


def find_problems(base_schemas, head_schemas, base_examples, head_examples, base_corpus=None, directions=None):
    """Return every problem of the head contracts compared with the base, as messages.

    `directions` maps a schema name to "In" or "Out"; a contract it does not list is an input.
    """
    problems = []
    directions = directions or {}
    documents = (base_examples, base_corpus or {})
    changed_examples = {name for name, text in head_examples.items() if base_examples.get(name) != text}
    for file_name in sorted(set(base_schemas) | set(head_schemas)):
        if not file_name.endswith(SCHEMA_SUFFIX):
            continue
        name = file_name[: -len(SCHEMA_SUFFIX)]
        if file_name not in head_schemas:
            problems.append(f"{name}: schema deleted, a major change")
            continue
        problems.extend(
            schema_problems(
                name,
                base_schemas.get(file_name),
                head_schemas[file_name],
                documents,
                changed_examples,
                directions.get(name),
            )
        )
    return problems


def main(arguments):
    if len(arguments) != 1:
        print(__doc__)
        return 2
    base = git("merge-base", arguments[0], "HEAD").strip()
    problems = find_problems(
        files_at(base, SCHEMAS),
        files_in_tree(SCHEMAS),
        files_at(base, EXAMPLES),
        files_in_tree(EXAMPLES),
        files_at(base, CORPUS),
        directions_of_tree(ROOT),
    )
    for problem in problems:
        print(problem)
    print(f"Compared {SCHEMAS} with {base}: {len(problems)} problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
