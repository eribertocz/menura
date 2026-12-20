"""CI-5.5: the `resources` of the release sheet (C6 DLV-5.9), measured, never estimated.

`memory_mib` is the peak resident memory of `menura compile` on the smallest conformance case
whose outcome is a plan, the smallest by the bytes of its case, model, catalog schema and
security context. `disk_mib` is the largest unpacked size of the release's archives: Menura keeps
no state, so its programs are all it needs on disk. Both are rounded up to whole MiB.

Runs on Linux, where the peak resident memory of a child process is known (`ru_maxrss`, KiB).
Needs PyYAML to read the case.

Usage: python3 -I scripts/release/release_resources.py <menura> <checkout> <release directory>
       <output.json>
"""
import json
import math
import pathlib
import resource
import subprocess
import sys
import tarfile
import tempfile
import zipfile

import yaml

MEBIBYTE = 1024 * 1024


class ResourcesError(Exception):
    """A resource could not be measured."""


def case_files(checkout, case):
    """The files a case compiles from: model, catalog schema, security context and catalog
    state when the model has one."""
    model = pathlib.Path(checkout) / "conformance" / "models" / case["model"]
    files = {
        "--model": model / "model.yaml",
        "--catalog-schema": model / "catalog-schema.json",
        "--security-context": model / "contexts" / case["security_context"],
    }
    if (model / "catalog-state.json").is_file():
        files["--catalog-state"] = model / "catalog-state.json"
    return files


def smallest_plan_case(checkout):
    """The `outcome: plan` case with the fewest bytes, and its path; ties go to the path that
    sorts first."""
    best = None
    for path in sorted((pathlib.Path(checkout) / "conformance" / "cases").rglob("*.yaml")):
        case = yaml.safe_load(path.read_text(encoding="utf-8"))
        if not isinstance(case, dict) or case.get("expect", {}).get("outcome") != "plan":
            continue
        size = path.stat().st_size + sum(file.stat().st_size for file in case_files(checkout, case).values())
        if best is None or size < best[0]:
            best = (size, path, case)
    if best is None:
        raise ResourcesError("no conformance case has the outcome plan")
    return best[1], best[2]


def compile_line(menura, checkout, case, scratch):
    """The `menura compile` command line of `case`, with its query and options as files."""
    line = [str(menura), "compile"]
    for flag, path in case_files(checkout, case).items():
        line += [flag, str(path)]
    query = pathlib.Path(scratch) / "query.json"
    query.write_text(json.dumps(case["query"]), encoding="utf-8")
    line += ["--query", str(query)]
    if case.get("load_options"):
        options = pathlib.Path(scratch) / "load-options.json"
        options.write_text(json.dumps(case["load_options"]), encoding="utf-8")
        line += ["--load-options", str(options)]
    return line


def memory_mib(menura, checkout):
    """The peak resident memory of compiling the smallest plan case, in whole MiB."""
    path, case = smallest_plan_case(checkout)
    with tempfile.TemporaryDirectory() as scratch:
        completed = subprocess.run(compile_line(menura, checkout, case, scratch), capture_output=True, check=False)
    if completed.returncode != 0:
        raise ResourcesError(f"menura compile of {path} exited {completed.returncode}: {completed.stderr!r}")
    peak_kib = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    return max(1, math.ceil(peak_kib / 1024))


def unpacked_size(archive):
    """The total size of the files of an archive, unpacked."""
    if archive.name.endswith(".zip"):
        with zipfile.ZipFile(archive) as content:
            return sum(entry.file_size for entry in content.infolist())
    with tarfile.open(archive, "r:gz") as content:
        return sum(member.size for member in content.getmembers() if member.isfile())


def disk_mib(directory):
    """The largest unpacked archive of `directory`, in whole MiB."""
    archives = [path for path in pathlib.Path(directory).iterdir() if path.name.endswith((".tar.gz", ".zip"))]
    if not archives:
        raise ResourcesError(f"{directory} holds no archive")
    return max(1, math.ceil(max(unpacked_size(archive) for archive in archives) / MEBIBYTE))


def main(arguments):
    if len(arguments) != 4:
        print(__doc__.split("Usage:")[1], file=sys.stderr)
        return 2
    menura, checkout, directory, output = arguments
    try:
        resources = {"memory_mib": memory_mib(menura, checkout), "disk_mib": disk_mib(directory)}
    except (ResourcesError, KeyError, OSError, yaml.YAMLError) as error:
        print(f"release_resources: {error}", file=sys.stderr)
        return 1
    pathlib.Path(output).write_text(json.dumps(resources) + "\n", encoding="utf-8")
    print(json.dumps(resources))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
