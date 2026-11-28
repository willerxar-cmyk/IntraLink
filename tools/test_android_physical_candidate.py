"""Physical qualification parser regressions; no ADB or device access."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from verify_android_physical_candidate import (
    COMMON, DEBUG, FIXTURES, PACKAGE, candidate, fixture_result, installed_path,
)


class PhysicalCandidateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.revision = "a" * 40
        metadata = {
            "validation_source_revision": self.revision,
            "source_clean_at_validation": True,
            "debug_and_test_signed": True,
            "release_signed": False,
            "version": "test",
            "version_code": 1,
            "abis": ["arm64-v8a"],
        }
        self.files = COMMON | {
            "intralink-android-capture-release-unsigned.apk",
            "intralink-android-capture-release-unsigned.aab",
        }
        for name in self.files:
            contents = json.dumps(metadata) if name == "CANDIDATE.json" else name
            (self.directory / name).write_text(contents, encoding="utf-8")
        self.sums = self.directory / "SHA256SUMS.txt"
        self.sums.write_text("".join(
            f"{hashlib.sha256((self.directory / name).read_bytes()).hexdigest()}  {name}\n"
            for name in sorted(self.files)), encoding="utf-8")

    def test_exact_candidate(self):
        metadata, manifest = candidate(self.directory, self.revision)
        self.assertEqual(metadata["version"], "test")
        self.assertEqual(len(manifest), 10)

    def test_wrong_revision_and_modified_apk(self):
        with self.assertRaises(ValueError):
            candidate(self.directory, "b" * 40)
        (self.directory / DEBUG).write_bytes(b"changed")
        with self.assertRaises(ValueError):
            candidate(self.directory, self.revision)

    def test_duplicate_and_traversal_rejected(self):
        original = self.sums.read_text(encoding="utf-8")
        for line in (original.splitlines()[0], "b" * 64 + "  ../bad"):
            with self.subTest(line=line):
                self.sums.write_text(original + line + "\n", encoding="utf-8")
                with self.assertRaises(ValueError):
                    candidate(self.directory, self.revision)

    def test_installed_single_package(self):
        good = f"/data/app/~~random==/{PACKAGE}-random==/base.apk"
        self.assertEqual(installed_path("package:" + good, PACKAGE), good)
        for bad in ("", "package:" + good + "\npackage:/data/app/split.apk",
                    "package:" + good.replace("random", "a;echo"),
                    "package:" + good.replace(PACKAGE, PACKAGE + ".test")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                installed_path(bad, PACKAGE)

    def test_complete_assertions_cannot_have_contradictory_suffix(self):
        marker = FIXTURES["sharedConsent"][0]
        with self.assertRaises(RuntimeError):
            fixture_result("sharedConsent", marker + " secure_review=false\nINSTRUMENTATION_CODE: -1")
        with self.assertRaises(RuntimeError):
            fixture_result("encoderFixture", FIXTURES["encoderFixture"][0] + "\nINSTRUMENTATION_CODE: -1")

    def test_fixture_requires_unique_success_and_exit(self):
        for mode, markers in FIXTURES.items():
            evidence = [marker + " codec=test frames=120" if marker.endswith(";")
                        else marker for marker in markers]
            good = "\n".join(evidence) + "\nINSTRUMENTATION_CODE: -1\n"
            self.assertEqual(fixture_result(mode, good), evidence)
            for bad in (good.replace("-1", "0"), good + "FAILED",
                        good + evidence[0], good.replace(evidence[0], "")):
                with self.subTest(mode=mode, bad=bad), self.assertRaises(RuntimeError):
                    fixture_result(mode, bad)


if __name__ == "__main__":
    unittest.main()
