"""Tests for the generated-only Windows WAN V15 package verifier."""
from __future__ import annotations

import hashlib
from pathlib import Path
import tempfile
import unittest

from verify_wan_v15_fixture import BINARY, verify_directory


REVISION = "a" * 40


class FixtureVerification(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.binary = b"MZ" + bytes(range(256))
        self.digest = hashlib.sha256(self.binary).hexdigest()
        (self.root / BINARY).write_bytes(self.binary)
        (self.root / "REVISION.txt").write_bytes((REVISION + "\r\n").encode("ascii"))
        (self.root / "SHA256SUMS.txt").write_bytes(
            f"{self.digest}  {BINARY}\r\n".encode("ascii")
        )

    def verify(self, revision=REVISION, digest=None):
        return verify_directory(self.root, revision, digest)

    def test_exact_package(self):
        self.assertEqual(self.verify(digest=self.digest),
                         (self.digest, len(self.binary)))

    def test_wrong_trusted_revision(self):
        with self.assertRaises(ValueError):
            self.verify("b" * 40)

    def test_wrong_trusted_hash(self):
        with self.assertRaises(ValueError):
            self.verify(digest="0" * 64)

    def test_changed_binary(self):
        (self.root / BINARY).write_bytes(b"MZchanged")
        with self.assertRaises(ValueError):
            self.verify()

    def test_extra_file(self):
        (self.root / "unexpected.exe").write_bytes(b"MZ")
        with self.assertRaises(ValueError):
            self.verify()

    def test_missing_manifest(self):
        (self.root / "SHA256SUMS.txt").unlink()
        with self.assertRaises(ValueError):
            self.verify()

    def test_manifest_path_and_duplicate_are_rejected(self):
        path = self.root / "SHA256SUMS.txt"
        for text in (
            f"{self.digest}  ../{BINARY}\n",
            f"{self.digest}  {BINARY}\n{self.digest}  {BINARY}\n",
        ):
            with self.subTest(text=text):
                path.write_bytes(text.encode("ascii"))
                with self.assertRaises(ValueError):
                    self.verify()

    def test_oversized_metadata(self):
        (self.root / "REVISION.txt").write_bytes(b"a" * 1024)
        with self.assertRaises(ValueError):
            self.verify()

    def test_non_windows_binary(self):
        self.binary = b"not an executable"
        (self.root / BINARY).write_bytes(self.binary)
        digest = hashlib.sha256(self.binary).hexdigest()
        (self.root / "SHA256SUMS.txt").write_text(f"{digest}  {BINARY}\n",
                                                   encoding="ascii")
        with self.assertRaises(ValueError):
            self.verify()

    def test_directory_entry(self):
        (self.root / BINARY).unlink()
        (self.root / BINARY).mkdir()
        with self.assertRaises(ValueError):
            self.verify()


if __name__ == "__main__":
    unittest.main()
