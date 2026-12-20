"""CI-5.6: `menura-<version>-sha256sums.txt`, the SHA-256 of every file the workflow attaches
other than itself and the signature bundles: the archives, the bills of materials, the release
sheet and the wheels. One line per file in the format of `sha256sum`, sorted by file name in byte
order (C6 DLV-4.1).

Usage:
  python3 -I scripts/release/release_checksums.py write <version> <directory>
  python3 -I scripts/release/release_checksums.py verify <checksums file> <directory>
"""
import hashlib
import pathlib
import sys

# The suffix of a signature bundle, which the checksums file never lists (CI-5.6).
BUNDLE_SUFFIX = ".sigstore.json"


class ChecksumsError(Exception):
    """A file does not match the checksums file."""


def checksums_name(version):
    """`menura-<version>-sha256sums.txt` (CI-5.6)."""
    return f"menura-{version}-sha256sums.txt"


def sha256_of(path):
    """The lowercase hexadecimal SHA-256 of the file at `path`."""
    digest = hashlib.sha256()
    with open(path, "rb") as stream:
        for block in iter(lambda: stream.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def listed_files(version, directory):
    """The files of `directory` the checksums file lists, sorted by name in byte order."""
    excluded = checksums_name(version)
    files = [
        path for path in pathlib.Path(directory).iterdir()
        if path.is_file() and path.name != excluded and not path.name.endswith(BUNDLE_SUFFIX)
    ]
    return sorted(files, key=lambda path: path.name.encode("utf-8"))


def render(version, directory):
    """The text of the checksums file for the files of `directory`."""
    files = listed_files(version, directory)
    if not files:
        raise ChecksumsError(f"{directory} holds no file to list")
    return "".join(f"{sha256_of(path)}  {path.name}\n" for path in files)


def write(version, directory):
    """Writes the checksums file into `directory`; returns its path."""
    destination = pathlib.Path(directory) / checksums_name(version)
    destination.write_bytes(render(version, directory).encode("utf-8"))
    return destination


def verify(checksums_file, directory):
    """A ChecksumsError unless every file the checksums file lists is in `directory` with its
    SHA-256 (CI-5.9)."""
    lines = pathlib.Path(checksums_file).read_text(encoding="utf-8").splitlines()
    if not lines:
        raise ChecksumsError(f"{checksums_file} is empty")
    for line in lines:
        expected, separator, name = line.partition("  ")
        path = pathlib.Path(directory) / name
        if not separator or not path.is_file():
            raise ChecksumsError(f"{name or line}: not found")
        if sha256_of(path) != expected:
            raise ChecksumsError(f"{name}: SHA-256 differs from the checksums file")


def main(arguments):
    try:
        if len(arguments) == 3 and arguments[0] == "write":
            print(write(arguments[1], arguments[2]))
            return 0
        if len(arguments) == 3 and arguments[0] == "verify":
            verify(arguments[1], arguments[2])
            return 0
    except (ChecksumsError, OSError) as error:
        print(f"release_checksums: {error}", file=sys.stderr)
        return 1
    print(__doc__.split("Usage:")[1], file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
