"""Packaging policy regressions using generated, non-distributable archives."""
from pathlib import Path
import tempfile
import unittest
import zipfile

from validate_android_candidate import ABIS, sha, verify_archive, verify_test_manifest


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


class InstrumentationManifestTests(unittest.TestCase):
    BADGING = "package: name='org.intralink.android.test' versionCode=''\n"
    XML = ('  E: instrumentation (line=9)\n'
           '    A: android:name(0x01010003)="org.intralink.android.OnboardingInstrumentation"\n'
           '    A: android:targetPackage(0x01010021)="org.intralink.android"\n'
           '  E: application (line=16)\n')

    def test_exact_runner_and_target(self):
        verify_test_manifest(self.BADGING, self.XML)

    def test_reject_wrong_or_duplicate_runner(self):
        for xml in (self.XML.replace("OnboardingInstrumentation", "Other"),
                    self.XML.replace('targetPackage(0x01010021)="org.intralink.android"',
                                     'targetPackage(0x01010021)="org.intralink.android.other"'),
                    self.XML + self.XML, ""):
            with self.subTest(xml=xml), self.assertRaises(ValueError):
                verify_test_manifest(self.BADGING, xml)
        with self.assertRaises(ValueError):
            verify_test_manifest(self.BADGING.replace(".test'", ".test.other'"), self.XML)


if __name__ == "__main__":
    unittest.main()
