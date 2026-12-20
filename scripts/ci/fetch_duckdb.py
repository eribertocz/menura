"""D.06 (#797): the DuckDB library the conformance runner links, downloaded from the release the
`libduckdb-sys` crate pins, and verified against a SHA-256 pinned here before any byte of it is
used. The build script of `libduckdb-sys` then links this copy (`DUCKDB_LIB_DIR`) instead of
downloading one itself, which it does without a checksum and reusing any archive on disk.

Usage: python3 -I scripts/ci/fetch_duckdb.py <directory> [--archive <path>]

It writes the library and headers into <directory> and, under GitHub Actions, appends
`DUCKDB_LIB_DIR`, `DUCKDB_INCLUDE_DIR` and `LD_LIBRARY_PATH` to `$GITHUB_ENV`. `--archive` uses
an archive already on disk instead of downloading it; it is verified the same way.
"""
import hashlib
import os
import pathlib
import platform
import sys
import tarfile
import tempfile
import subprocess

# The release of `.duckdb-release` in libduckdb-sys 1.20001.0 (Cargo.lock). Change both with the
# crate: a new crate version pins a new release, whose archives have new checksums.
RELEASE_URL = "https://install.duckdb.org/v2.0.1"

# The SHA-256 of each archive the CI runners use, by (system, machine). Only Linux x86_64 runs
# SQL on DuckDB in CI (E6-5.4); the other platforms build without the `duckdb` feature (PLT-1.2).
ARCHIVES = {
    ("Linux", "x86_64"): (
        "duckdb-shared-libs-linux-amd64.tar.gz",
        "e25502612fed533a243b61f23a2a574daad030e7e88906222a5f0ab30d06769e",
    ),
}

# The files of the archive the build needs: the library and the headers.
NEEDED = ("libduckdb.so", "duckdb.h")


class FetchError(Exception):
    """The library could not be fetched or did not match its pinned checksum."""


def archive_for(system, machine):
    """The archive name and pinned SHA-256 for a platform, or a FetchError."""
    try:
        return ARCHIVES[(system, machine)]
    except KeyError:
        raise FetchError(f"no pinned DuckDB archive for {system} {machine}") from None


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
    """Downloads `url` to the file `destination` with curl, which the runners have. Python's own
    client is refused by the download host (HTTP 403 on CI); the bytes are verified either way."""
    command = ["curl", "--fail", "--silent", "--show-error", "--location", "--retry", "3",
               "--output", str(destination), url]
    completed = subprocess.run(command, capture_output=True, text=True, check=False)
    if completed.returncode != 0:
        raise FetchError(f"downloading {url} failed: {completed.stderr.strip()}")


def extract(archive, directory):
    """Extracts the verified `archive` into `directory`, refusing links and paths outside it."""
    with tarfile.open(archive, "r:gz") as tar:
        tar.extractall(directory, filter="data")
    missing = [name for name in NEEDED if not (directory / name).is_file()]
    if missing:
        raise FetchError(f"{archive}: the archive lacks {', '.join(missing)}")


def fetch(directory, archive=None, system=None, machine=None):
    """Verifies the archive of this platform (downloading it unless `archive` is given) and
    extracts it into `directory`."""
    name, expected = archive_for(system or platform.system(), machine or platform.machine())
    directory = pathlib.Path(directory)
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as scratch:
        if archive is None:
            archive = pathlib.Path(scratch) / name
            download(f"{RELEASE_URL}/{name}", archive)
        verify(archive, expected)
        extract(archive, directory)
    return directory


def export(directory):
    """Appends the variables the build script and the test processes read to `$GITHUB_ENV`."""
    path = os.environ.get("GITHUB_ENV")
    if not path:
        return
    library_path = os.pathsep.join(filter(None, [str(directory), os.environ.get("LD_LIBRARY_PATH")]))
    with open(path, "a", encoding="utf-8") as environment:
        environment.write(f"DUCKDB_LIB_DIR={directory}\n")
        environment.write(f"DUCKDB_INCLUDE_DIR={directory}\n")
        environment.write(f"LD_LIBRARY_PATH={library_path}\n")


def main(arguments):
    if len(arguments) not in (1, 3) or (len(arguments) == 3 and arguments[1] != "--archive"):
        print("usage: fetch_duckdb.py <directory> [--archive <path>]", file=sys.stderr)
        return 2
    archive = pathlib.Path(arguments[2]) if len(arguments) == 3 else None
    try:
        directory = fetch(pathlib.Path(arguments[0]).resolve(), archive)
    except (FetchError, OSError) as error:
        print(f"fetch_duckdb: {error}", file=sys.stderr)
        return 1
    export(directory)
    print(f"DuckDB library verified and extracted into {directory}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
