"""Verify the extracted generated-only WAN V15 diagnostic package.

The expected revision and optional expected SHA-256 must come from a trusted
CI run or an independently verified peer. A self-consistent manifest alone is
not proof of publisher authenticity. This tool never executes the binary.
"""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import re
import stat

BINARY = "wan_v15_acceptance.exe"
FILES = {BINARY, "SHA256SUMS.txt", "REVISION.txt"}
MAX_BINARY_BYTES = 64 * 1024 * 1024
MAX_METADATA_BYTES = 256
REVISION = re.compile(r"[0-9a-f]{40}")
DIGEST = re.compile(r"[0-9a-f]{64}")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def reparse_point(info):
    return bool(getattr(info, "st_file_attributes", 0)
                & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0))


def read_line(path):
    with path.open("rb") as stream:
        raw = stream.read(MAX_METADATA_BYTES + 1)
    require(len(raw) <= MAX_METADATA_BYTES, "Oversized metadata")
    lines = raw.decode("ascii").splitlines()
    require(len(lines) == 1, "Expected exactly one metadata line")
    return lines[0]


def verify_directory(root, revision, expected_sha256=None):
    root = Path(root)
    require(REVISION.fullmatch(revision), "Invalid trusted revision")
    if expected_sha256 is not None:
        require(DIGEST.fullmatch(expected_sha256), "Invalid trusted SHA-256")

    info = root.lstat()
    require(stat.S_ISDIR(info.st_mode) and not reparse_point(info),
            "Fixture must be a regular directory")

    entries = {}
    for path in root.iterdir():
        require(path.name in FILES, "Unexpected package entry")
        info = path.lstat()
        require(stat.S_ISREG(info.st_mode) and not reparse_point(info),
                "Non-regular package entry")
        entries[path.name] = (path, info.st_size)
    require(entries.keys() == FILES, "Missing package entry")
    require(read_line(entries["REVISION.txt"][0]) == revision,
            "Fixture revision mismatch")

    manifest = read_line(entries["SHA256SUMS.txt"][0])
    digest, separator, name = manifest.partition("  ")
    require(separator and name == BINARY and DIGEST.fullmatch(digest),
            "Invalid fixture SHA-256 manifest")
    if expected_sha256 is not None:
        require(digest == expected_sha256, "Trusted SHA-256 mismatch")

    path, size = entries[BINARY]
    require(2 < size <= MAX_BINARY_BYTES, "Invalid binary size")
    hashed = hashlib.sha256()
    total = 0
    with path.open("rb") as stream:
        prefix = stream.read(2)
        require(prefix == b"MZ", "Expected a Windows executable")
        hashed.update(prefix)
        total += len(prefix)
        while chunk := stream.read(1024 * 1024):
            total += len(chunk)
            require(total <= MAX_BINARY_BYTES, "Binary exceeds size limit")
            hashed.update(chunk)
    require(total == size and hashed.hexdigest() == digest,
            "Fixture binary SHA-256 mismatch")
    return digest, total


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--sha256")
    args = parser.parse_args()
    try:
        digest, size = verify_directory(args.directory, args.revision, args.sha256)
    except (OSError, ValueError) as error:
        parser.exit(1, f"Fixture verification failed: {error}\n")
    print(f"WAN_V15_FIXTURE_VERIFIED revision={args.revision} "
          f"sha256={digest} bytes={size}")


if __name__ == "__main__":
    main()
