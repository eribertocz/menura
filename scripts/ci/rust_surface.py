"""The supported Rust surface of `core` and its comparison with the latest release tag (CON-6.6).

The supported surface is the set of items that the crate `core` exports at its root. This script
describes each of them from rustdoc JSON: its kind, its signature, its public fields and
variants, the methods of its inherent implementations and the traits it implements, with every
item reference written as `<crate>::<name>`. It then checks that:

- the crate documentation lists exactly the root items (section "Supported surface" of
  crates/core/src/lib.rs);
- no root item exposes the internal model (a type of the crate `menura_model`);
- no item of the surface at the latest release tag is removed or changed: a removed item, field,
  variant, method or trait implementation, a changed kind, a changed signature, or a changed
  field or variant type fails. Additions pass, except a field or variant added to an exhaustive
  struct or enum (one that is not `#[non_exhaustive]` and whose fields are all public), which
  breaks code that builds or matches it, even in the release where it becomes
  `#[non_exhaustive]`; becoming `#[non_exhaustive]` alone passes. An item
  of the tag that exposes the internal model is not part of the supported surface and is left out
  of the comparison.

rustdoc JSON (`--output-format json`) needs a nightly toolchain: both trees are documented with
the nightly pinned by date in the workflow, given in the environment variable COVERAGE_TOOLCHAIN
(T17), so both use one JSON format. Nothing built with it is shipped.

Usage:
  python3 scripts/ci/rust_surface.py compare BASE        build HEAD and BASE (a commit or tag)
  python3 scripts/ci/rust_surface.py compare-latest      BASE is the latest release tag of HEAD
Exit status: 0 when the surface is kept, 1 otherwise.
"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
CORE = "menura_core"
INTERNAL_MODEL_CRATE = "menura_model"
DOCUMENTED_CRATES = ("menura-core", "menura-contracts", "menura-model")
LIB = pathlib.Path("crates/core/src/lib.rs")
SURFACE_HEADING = "//! # Supported surface"
DOCUMENTED_LINK = re.compile(r"\[`([A-Za-z_][A-Za-z0-9_]*)`\]")
RELEASE_TAG_PATTERN = "v[0-9]*.[0-9]*.[0-9]*"
TOOLCHAIN_VARIABLE = "COVERAGE_TOOLCHAIN"
PINNED_NIGHTLY = re.compile(r"nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}")
NOISE = {"span", "docs", "links", "attrs", "deprecation", "crate_id", "id", "path"}


class Crates:
    """The rustdoc JSON documents of a tree, by crate name."""

    def __init__(self, documents):
        self.documents = documents

    def document(self, crate):
        return self.documents.get(crate)

    def resolve(self, document, identifier):
        """Return (document, item) of an item referenced from `document`, following external paths."""
        item = document["index"].get(str(identifier))
        if item is not None:
            return document, item
        summary = document["paths"].get(str(identifier))
        if summary is None:
            return None, None
        owner = self.document(summary["path"][0])
        if owner is None:
            return None, None
        for local, entry in owner["paths"].items():
            if entry["crate_id"] == 0 and entry["path"] == summary["path"] and local in owner["index"]:
                return owner, owner["index"][local]
        return None, None


def reference(document, identifier):
    """Write an item reference as `<crate>::<name>`, independent of private module paths."""
    summary = document["paths"].get(str(identifier))
    if summary is None:
        return f"<unresolved {identifier}>"
    return f"{summary['path'][0]}::{summary['path'][-1]}"


def normalized(document, value):
    """Return a JSON value with item ids replaced by references and source details left out."""
    if isinstance(value, dict):
        result = {key: normalized(document, entry) for key, entry in value.items() if key not in NOISE}
        if "id" in value and isinstance(value["id"], int):
            result["item"] = reference(document, value["id"])
        return result
    if isinstance(value, list):
        return [normalized(document, entry) for entry in value]
    return value


def field_types(document, identifiers):
    """Return {field name: type} for the visible fields of a struct or variant."""
    fields = {}
    for position, identifier in enumerate(identifiers or []):
        if identifier is None:
            continue
        item = document["index"][str(identifier)]
        fields[item["name"] or str(position)] = normalized(document, item["inner"]["struct_field"])
    return fields


def struct_fields(document, struct):
    kind = struct["kind"]
    if "plain" in kind:
        return field_types(document, kind["plain"]["fields"])
    if "tuple" in kind:
        return field_types(document, kind["tuple"])
    return {}


def variants(document, enumeration):
    """Return {variant name: its fields or discriminant} of an enum."""
    described = {}
    for identifier in enumeration["variants"]:
        item = document["index"][str(identifier)]
        kind = item["inner"]["variant"]["kind"]
        if isinstance(kind, dict) and "struct" in kind:
            shape = {"struct": field_types(document, kind["struct"]["fields"])}
        elif isinstance(kind, dict) and "tuple" in kind:
            shape = {"tuple": field_types(document, kind["tuple"])}
        else:
            shape = kind
        described[item["name"]] = {"kind": shape, "discriminant": item["inner"]["variant"]["discriminant"]}
    return described


def implementations(document, identifiers):
    """Return ({method name: signature}, sorted trait names) of the implementations of a type."""
    methods, traits = {}, set()
    for identifier in identifiers:
        implementation = document["index"][str(identifier)]["inner"]["impl"]
        if implementation["is_synthetic"] or implementation["blanket_impl"] is not None:
            continue
        if implementation["trait"] is not None:
            traits.add(reference(document, implementation["trait"]["id"]))
            continue
        for member in implementation["items"]:
            item = document["index"][str(member)]
            if item["visibility"] == "public" and "function" in item["inner"]:
                methods[item["name"]] = normalized(document, item["inner"]["function"])
    return methods, sorted(traits)


def is_non_exhaustive(item):
    """Whether a struct or enum is `#[non_exhaustive]`, in either form of rustdoc JSON attributes."""
    return any(attribute in ("non_exhaustive", "#[non_exhaustive]") for attribute in item["attrs"])


def exhaustive(item):
    """Whether code outside the crate can build a struct, or match an enum, naming every member."""
    if is_non_exhaustive(item):
        return False
    inner = item["inner"]
    if "enum" in inner:
        return not inner["enum"]["has_stripped_variants"]
    kind = inner["struct"]["kind"]
    if "plain" in kind:
        return not kind["plain"]["has_stripped_fields"]
    if "tuple" in kind:
        return None not in kind["tuple"]
    return True


def describe(document, item):
    """Return the description of one surface item; `origin` names where it is defined, and is not compared."""
    kind = next(iter(item["inner"]))
    inner = item["inner"][kind]
    description = {"kind": kind, "origin": reference(document, item["id"])}
    if kind in ("struct", "enum"):
        description["exhaustive"] = exhaustive(item)
        description["non_exhaustive"] = is_non_exhaustive(item)
        description["generics"] = normalized(document, inner["generics"])
        if kind == "struct":
            description["fields"] = struct_fields(document, inner)
        else:
            description["variants"] = variants(document, inner)
        description["methods"], description["traits"] = implementations(document, inner["impls"])
    else:
        description["signature"] = normalized(document, inner)
    return description


def surface(crates):
    """Return {root item name: description} of `core`."""
    document = crates.document(CORE)
    root = document["index"][str(document["root"])]
    items = {}
    for identifier in root["inner"]["module"]["items"]:
        item = document["index"][str(identifier)]
        if item["visibility"] != "public":
            continue
        if "use" in item["inner"]:
            owner, target = crates.resolve(document, item["inner"]["use"]["id"])
            name = item["inner"]["use"]["name"]
            items[name] = describe(owner, target) if target else {"kind": "unresolved"}
        else:
            items[item["name"]] = describe(document, item)
    return items


def exposes_internal_model(description):
    """Whether a description refers to a type of the internal model crate."""
    return f'"{INTERNAL_MODEL_CRATE}::' in json.dumps(description)


def without_internal_model(items):
    """Return the surface without the items, members and methods that expose the internal model."""
    kept = {}
    for name, description in items.items():
        if exposes_internal_model(description) and description["kind"] not in ("struct", "enum"):
            continue
        description = dict(description)
        for part in ("fields", "variants", "methods"):
            if part in description:
                description[part] = {
                    key: value for key, value in description[part].items() if not exposes_internal_model(value)
                }
        if not exposes_internal_model(description):
            kept[name] = description
    return kept


def changes(base, head):
    """Return the removed or changed items of the base surface, as messages."""
    found = []
    for name, before in sorted(base.items()):
        after = head.get(name)
        if after is None:
            found.append(f"{name}: removed")
        elif before["kind"] != after["kind"]:
            found.append(f"{name}: kind changed from {before['kind']} to {after['kind']}")
        else:
            found.extend(f"{name}: {change}" for change in member_changes(before, after))
    return found


def member_changes(before, after):
    """Return the changes of one item whose kind is kept."""
    found = []
    for part in ("signature", "generics"):
        if part in before and before[part] != after.get(part):
            found.append(f"{part} changed")
    for part in ("fields", "variants", "methods"):
        for member, value in sorted(before.get(part, {}).items()):
            if member not in after.get(part, {}):
                found.append(f"{part[:-1]} {member} removed")
            elif after[part][member] != value:
                found.append(f"{part[:-1]} {member} changed")
    for trait in sorted(set(before.get("traits", [])) - set(after.get("traits", []))):
        found.append(f"implementation of {trait} removed")
    return found + exhaustive_additions(before, after)


def exhaustive_additions(before, after):
    """Return the fields and variants added to a struct or enum that was exhaustive, including a
    private field, which makes it no longer buildable outside the crate; becoming
    `#[non_exhaustive]` is the one allowed way to stop being exhaustive."""
    if not before.get("exhaustive"):
        return []
    found = []
    if not after.get("exhaustive") and not after.get("non_exhaustive"):
        found.append(f"private member added to an exhaustive {before['kind']}")
    for part in ("fields", "variants"):
        for member in sorted(set(after.get(part, {})) - set(before.get(part, {}))):
            found.append(f"{part[:-1]} {member} added to an exhaustive {before['kind']}")
    return found


def documented_items(lib_text):
    """Return the item names the section "Supported surface" of the crate documentation links."""
    lines = lib_text.splitlines()
    try:
        start = lines.index(SURFACE_HEADING)
    except ValueError:
        return set()
    section = []
    for line in lines[start + 1 :]:
        if line.startswith("//! # ") or not line.startswith("//!"):
            break
        section.append(line)
    return set(DOCUMENTED_LINK.findall("\n".join(section)))


def head_problems(items, lib_text):
    """Return the problems of the surface at HEAD: undocumented or exposing the internal model."""
    problems = []
    documented = documented_items(lib_text)
    for name in sorted(set(items) - documented):
        problems.append(f"{name}: exported at the root of core but not listed in its documentation")
    for name in sorted(documented - set(items)):
        problems.append(f"{name}: listed in the documentation of core but not exported at its root")
    for name, description in sorted(items.items()):
        if exposes_internal_model(description):
            problems.append(f"{name}: exposes the internal model ({INTERNAL_MODEL_CRATE})")
    return problems


def build(tree, target):
    """Build the rustdoc JSON of the documented crates of a tree; return them by crate name."""
    environment = dict(os.environ, RUSTDOCFLAGS="-Z unstable-options --output-format json")
    environment["CARGO_TARGET_DIR"] = str(target)
    environment["RUSTUP_TOOLCHAIN"] = toolchain()
    command = ["cargo", "doc", "--quiet", "--locked", "--no-deps"]
    for crate in DOCUMENTED_CRATES:
        command += ["--package", crate]
    subprocess.run(command, cwd=tree, env=environment, check=True)
    documents = {}
    for crate in DOCUMENTED_CRATES:
        path = pathlib.Path(target) / "doc" / f"{crate.replace('-', '_')}.json"
        documents[crate.replace("-", "_")] = json.loads(path.read_text(encoding="utf-8"))
    return Crates(documents)


def toolchain():
    """The nightly toolchain pinned by date in the workflow (T17), from COVERAGE_TOOLCHAIN."""
    channel = os.environ.get(TOOLCHAIN_VARIABLE, "")
    if not PINNED_NIGHTLY.fullmatch(channel):
        raise SystemExit(f"{TOOLCHAIN_VARIABLE} must name a nightly pinned by date, nightly-YYYY-MM-DD")
    return channel


def git(*arguments):
    return subprocess.run(["git", *arguments], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def latest_release_tag():
    """The latest release tag reachable from HEAD."""
    return git("describe", "--tags", "--abbrev=0", "--match", RELEASE_TAG_PATTERN, "HEAD")


def compare(base):
    """Build HEAD and `base`, then print and count the problems; returns the exit status."""
    with tempfile.TemporaryDirectory() as directory:
        worktree = pathlib.Path(directory) / "base"
        git("worktree", "add", "--detach", str(worktree), base)
        try:
            head = surface(build(ROOT, ROOT / "target" / "surface-head"))
            before = without_internal_model(surface(build(worktree, ROOT / "target" / "surface-base")))
        finally:
            git("worktree", "remove", "--force", str(worktree))
    problems = head_problems(head, (ROOT / LIB).read_text(encoding="utf-8")) + changes(before, head)
    for problem in problems:
        print(problem)
    print(f"Compared the Rust surface of core with {base}: {len(problems)} problem(s).")
    return 1 if problems else 0


def main(arguments):
    if arguments[:1] == ["compare"] and len(arguments) == 2:
        return compare(arguments[1])
    if arguments == ["compare-latest"]:
        return compare(latest_release_tag())
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
