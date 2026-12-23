"""Changes of an output contract schema that a minor version cannot carry (CON-6.4).

A minor version of an output contract may add optional members, and nothing else: removing a
member, making one required, changing a member's type or meaning, and adding a value to an
existing enumeration are major changes. Two versions of a schema are compared node by node: a
new member of `properties` that is not required, and a new entry of `$defs`, are the only
additions allowed; annotations (`description`, `title`, ...) may change freely; any other
difference is reported. A changed `$ref` is reported as it is written, without resolving it.
"""
import json

ANNOTATIONS = {"$id", "$schema", "$comment", "$anchor", "title", "description", "examples", "default", "deprecated"}
SCHEMA_LISTS = ("allOf", "anyOf", "oneOf", "prefixItems")
ADDITIVE_MAPS = ("properties", "$defs")


def canonical(value):
    """Write a JSON value in one canonical text, so that equal values compare equal."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def output_changes(before, after):
    """Return every change from the before schema to the after one that is not an optional member, sorted."""
    changes = []
    compare(before, after, "#", changes)
    return sorted(set(changes))


def compare(before, after, path, changes):
    """Record every difference between two nodes that is not an allowed addition."""
    if isinstance(before, dict) and isinstance(after, dict):
        compare_objects(before, after, path, changes)
    elif canonical(before) != canonical(after):
        changes.append(f"{path}: changed")


def compare_objects(before, after, path, changes):
    """Compare two schema objects keyword by keyword, annotations left out."""
    keywords = (set(before) | set(after)) - ANNOTATIONS
    for keyword in sorted(keywords):
        where = f"{path}/{keyword}"
        if keyword not in after:
            changes.append(f"{where}: removed")
        elif keyword not in before:
            changes.append(f"{where}: added")
        elif keyword in ADDITIVE_MAPS:
            compare_maps(before[keyword], after[keyword], where, after.get("required", []), changes)
        elif keyword == "required":
            compare_required(before[keyword], after[keyword], where, changes)
        elif keyword == "enum":
            compare_enumerations(before[keyword], after[keyword], where, changes)
        elif keyword in SCHEMA_LISTS:
            compare_lists(before[keyword], after[keyword], where, changes)
        else:
            compare(before[keyword], after[keyword], where, changes)


def compare_maps(before, after, path, required, changes):
    """Compare `properties` or `$defs`: an entry may be added (a member only if optional), never removed."""
    if not isinstance(before, dict) or not isinstance(after, dict):
        compare(before, after, path, changes)
        return
    for name in sorted(set(before) - set(after)):
        changes.append(f"{path}/{name}: removed")
    for name in sorted(set(after) - set(before)):
        if path.endswith("/properties") and name in required:
            changes.append(f"{path}/{name}: added as a required member")
    for name in sorted(set(before) & set(after)):
        compare(before[name], after[name], f"{path}/{name}", changes)


def compare_required(before, after, path, changes):
    """Record a member made required or no longer required."""
    for name in sorted(set(after) - set(before)):
        changes.append(f"{path}: {name} made required")
    for name in sorted(set(before) - set(after)):
        changes.append(f"{path}: {name} no longer required")


def compare_enumerations(before, after, path, changes):
    """Record a value added to or removed from an enumeration."""
    old, new = {canonical(value) for value in before}, {canonical(value) for value in after}
    for value in sorted(new - old):
        changes.append(f"{path}: value {value} added to an existing enumeration")
    for value in sorted(old - new):
        changes.append(f"{path}: value {value} removed")


def compare_lists(before, after, path, changes):
    """Compare two lists of sub-schemas position by position."""
    if not isinstance(before, list) or not isinstance(after, list) or len(before) != len(after):
        compare(before, after, path, changes)
        return
    for index, (old, new) in enumerate(zip(before, after)):
        compare(old, new, f"{path}/{index}", changes)
