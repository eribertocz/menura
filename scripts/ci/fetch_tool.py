"""T17 of spec/05-engineering-standards.md: the test tools CI installs, `cargo-llvm-cov` and
`cargo-mutants`, at a version and a SHA-256 pinned here. The `.crate` archive of the pinned
version is downloaded from crates.io and verified before any byte of it is used; it is then
extracted, and the caller builds it with `cargo install --locked --path`, so the tool's own
`Cargo.lock` pins its dependencies. The tools are never dependencies of the workspace.

Usage: python3 -I scripts/ci/fetch_tool.py <tool> <directory> [--archive <path>]

It writes the extracted package into <directory>/<tool>-<version> and prints that path.
`--archive` uses an archive already on disk instead of downloading it; it is verified the same
way.
"""
import hashlib
import pathlib
import subprocess
import sys
import tarfile
import tempfile

DOWNLOAD_URL = "https://static.crates.io/crates/{name}/{name}-{version}.crate"

# The pinned version and the SHA-256 of its `.crate` archive, which is also the checksum of the
# crates.io index for that version. Change both together.
TOOLS = {
    "cargo-llvm-cov": ("0.9.4", "3b3c5d7dcee217b17526b88398dd92f95ff43929bc454eaaeccfced90f86f19f"),
    "cargo-mutants": ("27.1.0", "07072e7bcdeb425d5e5fdbfd9f15a2c749e23cb2edf5ef40aee5876760ae1cf9"),
}


class FetchError(Exception):
    """The tool could not be fetched or did not match its pinned checksum."""


def pinned(tool):
    """The pinned version and SHA-256 of `tool`, or a FetchError."""
    try:
        return TOOLS[tool]
    except KeyError:
        raise FetchError(f"no pinned version of {tool}") from None


def sha256_of(path):
    """The lowercase hexadecimal SHA-256 of the file at `path`."""
    digest = hashlib.sha256()
    with open(path, "rb") as stream:
        for block in iter(lambda: stream.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def verify(path, expected):
    """Raises FetchError unless the file at `path` has the SHA-256 `expected`."""
    actual = sha256_of(path)
    if actual != expected:
        raise FetchError(f"{path}: SHA-256 {actual}, pinned {expected}; nothing was extracted")


def download(url, destination):
    """Downloads `url` to the file `destination` with curl, which the runners have, as
    fetch_duckdb.py does; the bytes are verified either way."""
    command = ["curl", "--fail", "--silent", "--show-error", "--location", "--retry", "3",
               "--output", str(destination), url]
    completed = subprocess.run(command, capture_output=True, text=True, check=False)
    if completed.returncode != 0:
        raise FetchError(f"downloading {url} failed: {completed.stderr.strip()}")


def extract(archive, directory, package):
    """Extracts the verified `archive` into `directory`, refusing links and paths outside it; the
    archive holds one folder, `package`, with its `Cargo.toml`."""
    with tarfile.open(archive, "r:gz") as tar:
        tar.extractall(directory, filter="data")
    if not (directory / package / "Cargo.toml").is_file():
        raise FetchError(f"{archive}: the archive has no {package}/Cargo.toml")
    return directory / package


def fetch(tool, directory, archive=None):
    """Verifies the pinned archive of `tool` (downloading it unless `archive` is given) and
    extracts it into `directory`; returns the package folder."""
    version, expected = pinned(tool)
    package = f"{tool}-{version}"
    directory = pathlib.Path(directory)
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as scratch:
        if archive is None:
            archive = pathlib.Path(scratch) / f"{package}.crate"
            download(DOWNLOAD_URL.format(name=tool, version=version), archive)
        verify(archive, expected)
        return extract(archive, directory, package)


def main(arguments):
    """Fetch the tool of the first argument into the directory of the second."""
    if len(arguments) not in (2, 4) or (len(arguments) == 4 and arguments[2] != "--archive"):
        print("usage: fetch_tool.py <tool> <directory> [--archive <path>]", file=sys.stderr)
        return 2
    archive = pathlib.Path(arguments[3]) if len(arguments) == 4 else None
    try:
        folder = fetch(arguments[0], pathlib.Path(arguments[1]).resolve(), archive)
    except (FetchError, OSError, tarfile.TarError) as error:
        print(f"fetch_tool: {error}", file=sys.stderr)
        return 1
    print(folder)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
