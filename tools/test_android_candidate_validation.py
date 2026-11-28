"""Packaging policy regressions using generated, non-distributable archives."""
from pathlib import Path
import tempfile
import unittest
import zipfile

from validate_android_candidate import ABIS, sha, verify_archive


class NativeArchiveTests(unittest.TestCase):
    def test_mismatched_native_output_is_rejected_before_elf_inspection(self):
        for prefix in ("", "base/"):
            with self.subTest(prefix=prefix), tempfile.TemporaryDirectory() as directory:
                archive = Path(directory) / "candidate.zip"
                with zipfile.ZipFile(archive, "w") as output:
                    for abi in ABIS:
                        output.writestr(f"{prefix}lib/{abi}/libintralink_android.so",
                                        b"previous test-only library")
                expected = {abi: {"generated": sha(b"current test-only library"),
                                  "ndk_stripped": sha(b"current stripped test-only library")}
                            for abi in ABIS}
                with self.assertRaisesRegex(ValueError, "does not match the current build"):
                    verify_archive(archive, prefix, expected)

    def test_unexpected_abi_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "candidate.zip"
            with zipfile.ZipFile(archive, "w") as output:
                output.writestr("lib/armeabi-v7a/libintralink_android.so", b"test-only")
            with self.assertRaisesRegex(ValueError, "Unexpected packaged native library set"):
                verify_archive(archive, "", {})


if __name__ == "__main__":
    unittest.main()
