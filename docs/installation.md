# Installing Menura

From 1.6.0 every release of Menura carries the command-line programs `menura` and `menura-mcp`
for five platforms and the Python package as one wheel per platform, attached to its
[GitHub release](https://github.com/eribertocz/menura/releases) (CI-5). Nothing is published to
a package index: not PyPI, not crates.io, not any other registry (CI-5.10). Download the files
from the release page, or with `gh release download v<version> --repo eribertocz/menura`.

In the commands below, replace `<version>` with the release version, such as `1.6.0`.

## Which files a release has

| File | What it is |
|---|---|
| `menura-<version>-<platform>.tar.gz` | The programs for Linux and macOS: `linux-x86-64`, `linux-arm64`, `macos-x86-64`, `macos-arm64` |
| `menura-<version>-windows-x86-64.zip` | The programs for Windows |
| `menura-<version>-<platform>.cdx.json` | The bill of materials of each archive (CycloneDX 1.5) |
| `menura-<version>-cp310-abi3-<platform tag>.whl` | The Python package for one platform |
| `menura-<version>-release.json` | The release sheet of the platform's delivery contract |
| `menura-<version>-sha256sums.txt` | The SHA-256 of every file above |
| `<file>.sigstore.json` | The signature and build provenance of `<file>` |

Each archive holds, at its root, `menura`, `menura-mcp` (`.exe` on Windows), `LICENSE` and
`NOTICES`, the licenses of the third-party crates the programs contain. The Linux programs are
linked statically: they need no library of the system.

## Verify a download

Verify every file before you use it: its SHA-256 against the checksums file, and the checksums
file, or the file itself, against its Sigstore bundle.

**Checksums.** In the directory that holds the downloaded files:

```sh
# Linux
sha256sum --check --ignore-missing menura-<version>-sha256sums.txt
# macOS
shasum -a 256 --check --ignore-missing menura-<version>-sha256sums.txt
```

```powershell
# Windows (PowerShell): compare the printed hash with the file's line of the checksums file.
(Get-FileHash -Algorithm SHA256 menura-<version>-windows-x86-64.zip).Hash.ToLower()
Select-String -Path menura-<version>-sha256sums.txt -Pattern 'windows-x86-64.zip'
```

Each line must say `OK`, or the two hashes must be equal. Any other result means the file is not
the one the release published: delete it.

**Signatures.** Each bundle is a keyless Sigstore signature, recorded in the public transparency
log, made by the workflow `.github/workflows/release-distribution.yml` of `eribertocz/menura`
for the tag `v<version>`. With the GitHub CLI:

```sh
gh attestation verify menura-<version>-sha256sums.txt --repo eribertocz/menura \
  --bundle menura-<version>-sha256sums.txt.sigstore.json
```

Or with `cosign`:

```sh
cosign verify-blob-attestation --type slsaprovenance1 \
  --bundle menura-<version>-sha256sums.txt.sigstore.json \
  --certificate-identity "https://github.com/eribertocz/menura/.github/workflows/release-distribution.yml@refs/tags/v<version>" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  menura-<version>-sha256sums.txt
```

A verified checksums file vouches for every file it lists; you can also verify each file with its
own bundle in the same way.

## Install the programs

**Linux and macOS.**

```sh
mkdir -p ~/.local/bin
tar -xzf menura-<version>-<platform>.tar.gz -C ~/.local/bin menura menura-mcp
menura --version   # menura <version>, when ~/.local/bin is on your PATH
```

On macOS, a program downloaded with a browser is quarantined; downloads made with
`gh release download` or `curl` are not. If macOS refuses to run it, remove the quarantine
attribute after verifying the archive: `xattr -d com.apple.quarantine ~/.local/bin/menura*`.

**Windows (PowerShell).**

```powershell
Expand-Archive menura-<version>-windows-x86-64.zip -DestinationPath "$env:LOCALAPPDATA\menura"
& "$env:LOCALAPPDATA\menura\menura.exe" --version
```

Add the folder to your `PATH` to call `menura` by name. `menura-mcp` is the MCP server: an MCP
client starts it as a program over standard input and output.

## Install the Python package

The wheel works with CPython 3.10 and later (`cp310-abi3`, ARC-6.3). Download the wheel of your
platform, verify it, and install the file itself, never a name from an index:

```sh
python3 -m pip install ./menura-<version>-cp310-abi3-<platform tag>.whl
python3 -c "import menura; print(menura.__name__)"
```

The platform tag in the wheel's name says which systems it installs on; `pip` refuses a wheel
that does not match yours.

## What is supported

Support is claimed only for the rows of the compatibility matrix attached to each release,
`compatibility-matrix.md` and `compatibility-matrix.json` (CI-4.4). A platform or Python version
the matrix does not list is unverified, not supported, even when a file for it is published.

## Build from source

See the quick start of the [README](../README.md#quick-start).
