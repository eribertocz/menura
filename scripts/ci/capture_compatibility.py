"""Capture the compatibility suite of a release (spec/08-conformance-suite.md CS-6.1, CON-6.5).

At a release tag, the conformance runner of that tag computes, for every conformance case, the
calls of the case (its input documents and its options) and the document `core` returns for
each: its `wrapper-parity` binary writes them as a manifest. This script builds that runner in a
worktree of the tag, runs it there, and stores what it wrote under
`conformance/compat/<version>/`, never edited by hand:

- `calls.json`: `{"version", "tag", "calls": [...]}`; each call has `case`, `command`,
  `arguments` (a list of `[name, {"document": <sha256>}]` or `[name, {"options": <value>}]`, in
  the order of the call) and `output` (`{"document": <sha256>, "is_error": <bool>,
  "audit_record": <sha256> or null}`). Calls refused with a usage error are left out: they
  return no document.
- `documents/<sha256>`: every input and output document, by the SHA-256 of its bytes.
- `schemas/<name>.schema.json`: the JSON Schema of every contract at the tag, from which the
  consumer schemas of CON-6.4 are derived.

Usage: python3 scripts/ci/capture_compatibility.py TAG VERSION
Exit status: 0 when the capture is written, 2 on a usage error; a failed build, run or git
command stops the script with its error.
"""
import hashlib
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
COMPAT = ROOT / "conformance" / "compat"
SCHEMAS = pathlib.Path("spec/contracts/schemas")


def digest(content):
    """The SHA-256 of bytes, in lowercase hexadecimal."""
    return hashlib.sha256(content).hexdigest()


class DocumentStore:
    """The documents of a capture, each stored once under the SHA-256 of its bytes."""

    def __init__(self):
        self.documents = {}

    def add(self, content):
        name = digest(content)
        self.documents[name] = content
        return name


def argument_bytes(value, tree):
    """The bytes of a manifest document argument: a fixture file of the tree, or a text."""
    if "path" in value:
        path = pathlib.Path(value["path"])
        return (path if path.is_absolute() else tree / path).read_bytes()
    return value["text"].encode("utf-8")


def captured_call(call, store, tree):
    """The capture of one manifest call, or None for a call refused with a usage error."""
    expected = call["expected"]
    if "usage_error" in expected:
        return None
    arguments = []
    for name, value in call["arguments"].items():
        if "options" in value:
            arguments.append([name, {"options": value["options"]}])
        else:
            arguments.append([name, {"document": store.add(argument_bytes(value, tree))}])
    audit_record = expected.get("audit_record")
    return {
        "case": call["case"],
        "command": call["command"],
        "arguments": arguments,
        "output": {
            "document": store.add(expected["document"].encode("utf-8")),
            "is_error": expected["is_error"],
            "audit_record": None if audit_record is None else store.add(audit_record.encode("utf-8")),
        },
    }


def capture(manifest, tree, version, tag):
    """Return (calls document, document store) of a manifest written in `tree` at `tag`."""
    store = DocumentStore()
    calls = [captured_call(call, store, tree) for call in manifest["calls"]]
    return {"version": version, "tag": tag, "calls": [call for call in calls if call is not None]}, store


def write_capture(destination, calls, store, schemas_tree):
    """Write a capture to `destination`, replacing an earlier one."""
    if destination.exists():
        shutil.rmtree(destination)
    (destination / "documents").mkdir(parents=True)
    (destination / "schemas").mkdir()
    (destination / "calls.json").write_text(json.dumps(calls, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    for name, content in sorted(store.documents.items()):
        (destination / "documents" / name).write_bytes(content)
    for schema in sorted((schemas_tree / SCHEMAS).glob("*.schema.json")):
        shutil.copyfile(schema, destination / "schemas" / schema.name)


def run(command, cwd):
    subprocess.run(command, cwd=cwd, check=True)


def manifest_at(tree, work):
    """Build the runner and wrappers of `tree`, run `wrapper-parity` there, and return its manifest."""
    run(["cargo", "build", "--locked", "--quiet", "--package", "menura-cli", "--package", "menura-mcp",
         "--package", "menura-conformance-runner", "--bin", "menura", "--bin", "menura-mcp",
         "--bin", "wrapper-parity"], tree)
    binaries = tree / "target" / "debug"
    manifest = work / "manifest.json"
    run([str(binaries / "wrapper-parity"), "conformance", "--cli", str(binaries / "menura"),
         "--mcp", str(binaries / "menura-mcp"), "--manifest", str(manifest), "--work", str(work / "calls")], tree)
    return json.loads(manifest.read_text(encoding="utf-8"))


def main(arguments):
    if len(arguments) != 2:
        print(__doc__)
        return 2
    tag, version = arguments
    with tempfile.TemporaryDirectory() as directory:
        work = pathlib.Path(directory)
        tree = work / "tag"
        run(["git", "worktree", "add", "--detach", str(tree), tag], ROOT)
        try:
            calls, store = capture(manifest_at(tree, work), tree, version, tag)
            write_capture(COMPAT / version, calls, store, tree)
        finally:
            run(["git", "worktree", "remove", "--force", str(tree)], ROOT)
    print(f"captured {len(calls['calls'])} calls and {len(store.documents)} documents of {tag}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
