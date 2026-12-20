"""CI-5.3: the bill of materials of one archive, one CycloneDX 1.5 JSON document.

`cargo-cyclonedx`, pinned in the workflow, writes one document per program from `Cargo.lock`
for the archive's target, without development or build dependencies. This module joins the two
documents of `menura` and `menura-mcp` into the one document of the archive: its root component
is Menura at the release version; the two programs are components of their own (C6 DLV-4.5);
every crate is a component with its version, its SPDX license expression and its package URL
`pkg:cargo/<name>@<version>`; and the dependency relations of both documents are kept. It only
rearranges what the tool wrote: it adds no crate and no license.

References that the tool writes with absolute paths of the build machine become package URLs,
and the document gets no time stamp and a serial number derived from its name, so the same
inputs give the same bytes.

Usage: python3 -I scripts/release/release_bom.py <platform> <version> <menura.cdx.json>
       <menura-mcp.cdx.json> <output-directory>
"""
import json
import pathlib
import re
import sys
import uuid

# The programs of an archive, in the order of the inputs.
PROGRAMS = ("menura", "menura-mcp")

# The namespace of the serial numbers, so that the same file name gives the same number.
SERIAL_NAMESPACE = uuid.UUID("8f3d7f0e-5a43-4f39-9c3e-6d0b6a8b5a10")

# `<source>#<name>@<version>`, the package identifier cargo writes in a reference.
PACKAGE_ID = re.compile(r"#(?P<name>[A-Za-z0-9_-]+)@(?P<version>[^\s#?]+)$")


class BomError(Exception):
    """The documents of the tool cannot be joined."""


def bom_name(platform, version):
    """`menura-<version>-<platform>.cdx.json` (CI-5.3)."""
    return f"menura-{version}-{platform}.cdx.json"


def package_url(name, version):
    """`pkg:cargo/<name>@<version>` (CI-5.3)."""
    return f"pkg:cargo/{name}@{version}"


def reference(raw):
    """The package URL of a reference the tool wrote, such as
    `path+file:///…/crates/core#menura-core@1.6.0` or `registry+…#serde@1.0.0`."""
    match = PACKAGE_ID.search(raw)
    if not match:
        raise BomError(f"reference `{raw}` names no package")
    return package_url(match.group("name"), match.group("version"))


def crate_component(component):
    """A crate of the tool's `components`, with its package URL as reference and no build
    machine path."""
    licenses = component.get("licenses")
    if not licenses:
        raise BomError(f"crate {component.get('name')} has no license")
    url = package_url(component["name"], component["version"])
    result = {
        "type": component.get("type", "library"),
        "bom-ref": url,
        "name": component["name"],
        "version": component["version"],
        "licenses": licenses,
        "purl": url,
    }
    if component.get("description"):
        result["description"] = component["description"]
    return result


def program_component(document, program):
    """The program of one document, a component named after it (C6 DLV-4.5), with the package
    URL of the crate that builds it."""
    root = document["metadata"]["component"]
    if root.get("name") != program:
        raise BomError(f"the document describes `{root.get('name')}`, expected `{program}`")
    crate = reference(root["bom-ref"])
    return {
        "type": "application",
        "bom-ref": f"{crate}#{program}",
        "name": program,
        "version": root["version"],
        "licenses": root["licenses"],
        "purl": crate,
    }, root["bom-ref"]


def join(version, platform, documents):
    """The document of the archive from the tool's documents of `PROGRAMS`, in that order."""
    components, dependencies, tools = {}, {}, []
    root_ref = package_url("menura", version)
    for document, program in zip(documents, PROGRAMS, strict=True):
        if document.get("specVersion") != "1.5":
            raise BomError(f"the document of {program} is CycloneDX {document.get('specVersion')}, expected 1.5")
        component, raw_root = program_component(document, program)
        components[component["bom-ref"]] = component
        dependencies.setdefault(root_ref, set()).add(component["bom-ref"])
        for crate in document.get("components", []):
            joined = crate_component(crate)
            components.setdefault(joined["bom-ref"], joined)
        for relation in document.get("dependencies", []):
            source = component["bom-ref"] if relation["ref"] == raw_root else reference(relation["ref"])
            targets = dependencies.setdefault(source, set())
            targets.update(reference(target) for target in relation.get("dependsOn", []))
        for tool in document.get("metadata", {}).get("tools", []):
            if tool not in tools:
                tools.append(tool)
    name = bom_name(platform, version)
    return {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "serialNumber": f"urn:uuid:{uuid.uuid5(SERIAL_NAMESPACE, name)}",
        "version": 1,
        "metadata": {
            "tools": tools,
            "component": {
                "type": "application",
                "bom-ref": root_ref,
                "name": "menura",
                "version": version,
                "purl": root_ref,
            },
        },
        "components": [components[key] for key in sorted(components)],
        "dependencies": [
            {"ref": key, "dependsOn": sorted(dependencies[key])} for key in sorted(dependencies)
        ],
    }


def main(arguments):
    if len(arguments) != 5:
        print(__doc__.split("Usage:")[1], file=sys.stderr)
        return 2
    platform, version, menura, mcp, output = arguments
    try:
        documents = [json.loads(pathlib.Path(path).read_text(encoding="utf-8")) for path in (menura, mcp)]
        joined = join(version, platform, documents)
    except (BomError, KeyError, OSError, ValueError) as error:
        print(f"release_bom: {error}", file=sys.stderr)
        return 1
    destination = pathlib.Path(output) / bom_name(platform, version)
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(json.dumps(joined, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(destination)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
