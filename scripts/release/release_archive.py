"""CI-5.2: the archive of one platform, and the check of the version its program prints.

Each archive holds at its root, with no enclosing directory and nothing else, `menura` and
`menura-mcp` (`.exe` on Windows, executable bit set elsewhere), `LICENSE` and the notices file.
The entries carry fixed times, owners and modes, so the same files give the same archive.

Usage:
  python3 -I scripts/release/release_archive.py pack <platform> <version> <staging> <output-directory>
  python3 -I scripts/release/release_archive.py check-version <program> <version>
  python3 -I scripts/release/release_archive.py check-static <program>
"""
import gzip
import io
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import zipfile

# The platforms of C6 DLV-2.2 and their archive formats (CI-5.2).
PLATFORMS = {
    "linux-x86-64": "tar.gz",
    "linux-arm64": "tar.gz",
    "macos-x86-64": "tar.gz",
    "macos-arm64": "tar.gz",
    "windows-x86-64": "zip",
}

# The programs of every archive (CI-5.2); the `semantic-compiler` alias is not distributed.
PROGRAMS = ("menura", "menura-mcp")

# The notices file: the license texts of every crate linked into the programs (CI-5.2).
NOTICES = "NOTICES"

# The other regular files of every archive.
DOCUMENTS = ("LICENSE", NOTICES)

# The time of every entry: 1980-01-01, the earliest a zip entry can carry.
ENTRY_TIME = (1980, 1, 1, 0, 0, 0)
ENTRY_EPOCH = 315532800

# The wordings `file` prints for a statically linked executable: `statically linked`, and
# `static-pie linked` for a position-independent one (DLV-2.3, DLV-2.4).
STATIC_LINKING = re.compile(r"\b(?:statically|static-pie) linked\b")

# The wordings `file` prints for an executable that needs a dynamic loader.
DYNAMIC_LINKING = re.compile(r"\bdynamically linked\b|\binterpreter\b")


class ArchiveError(Exception):
    """An archive cannot be made from the staged files."""


def archive_name(platform, version):
    """`menura-<version>-<platform>.tar.gz`, or `.zip` on Windows (CI-5.2)."""
    try:
        return f"menura-{version}-{platform}.{PLATFORMS[platform]}"
    except KeyError:
        raise ArchiveError(f"`{platform}` is not a platform of C6 DLV-2.2") from None


def entries(platform):
    """The entry names of an archive and whether each is a program, in archive order."""
    suffix = ".exe" if platform.startswith("windows-") else ""
    return [(program + suffix, True) for program in PROGRAMS] + [(name, False) for name in DOCUMENTS]


def staged_files(platform, staging):
    """The staged file of each entry; an ArchiveError naming a missing one."""
    files = []
    for name, is_program in entries(platform):
        path = pathlib.Path(staging) / name
        if not path.is_file():
            raise ArchiveError(f"{path} is missing")
        files.append((name, path, is_program))
    return files


def write_tar_gz(files, destination):
    """A gzip-compressed tar of `files`, with fixed times, owners and modes."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, path, is_program in files:
            data = path.read_bytes()
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mode = 0o755 if is_program else 0o644
            info.mtime = ENTRY_EPOCH
            info.uid = info.gid = 0
            info.uname = info.gname = ""
            tar.addfile(info, io.BytesIO(data))
    with open(destination, "wb") as raw:
        with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as compressed:
            compressed.write(buffer.getvalue())


def write_zip(files, destination):
    """A zip of `files`, with fixed times."""
    with zipfile.ZipFile(destination, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for name, path, is_program in files:
            info = zipfile.ZipInfo(name, date_time=ENTRY_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = (0o100755 if is_program else 0o100644) << 16
            archive.writestr(info, path.read_bytes())


def pack(platform, version, staging, output_directory):
    """Writes the archive of `platform` from the files of `staging`; returns its path."""
    name = archive_name(platform, version)
    files = staged_files(platform, staging)
    destination = pathlib.Path(output_directory) / name
    destination.parent.mkdir(parents=True, exist_ok=True)
    if PLATFORMS[platform] == "zip":
        write_zip(files, destination)
    else:
        write_tar_gz(files, destination)
    return destination


def check_version(program, version):
    """An ArchiveError unless `<program> --version` prints exactly `menura <version>` and ends
    with status 0 (ARC-5.11)."""
    completed = subprocess.run([str(program), "--version"], capture_output=True, check=False)
    expected = f"{pathlib.Path(program).stem} {version}\n".encode()
    if completed.returncode != 0 or completed.stdout != expected:
        raise ArchiveError(
            f"{program} --version printed {completed.stdout!r} with status {completed.returncode}, "
            f"expected {expected!r} and 0"
        )


def is_statically_linked(description):
    """Whether `description`, the output of `file`, describes a statically linked executable:
    one of the static wordings, and no dynamic loader (DLV-2.3, DLV-2.4)."""
    return bool(STATIC_LINKING.search(description)) and not DYNAMIC_LINKING.search(description)


def check_static(program):
    """Prints what `file` says of `program`; an ArchiveError unless it is statically linked."""
    completed = subprocess.run(["file", "-b", str(program)], capture_output=True, text=True, check=False)
    description = completed.stdout.strip()
    print(f"{program}: {description}")
    if completed.returncode != 0 or not is_statically_linked(description):
        raise ArchiveError(f"{program} is not statically linked (DLV-2.3, DLV-2.4): {description!r}")


def main(arguments):
    try:
        if len(arguments) == 5 and arguments[0] == "pack":
            print(pack(*arguments[1:]))
            return 0
        if len(arguments) == 3 and arguments[0] == "check-version":
            check_version(arguments[1], arguments[2])
            return 0
        if len(arguments) == 2 and arguments[0] == "check-static":
            check_static(arguments[1])
            return 0
    except (ArchiveError, OSError) as error:
        print(f"release_archive: {error}", file=sys.stderr)
        return 1
    print(__doc__.split("Usage:")[1], file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
