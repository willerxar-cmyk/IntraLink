"""Regression tests for incremental RGB roundtrip evidence."""
from pathlib import Path
import tempfile
import unittest

from verify_compact_incremental_roundtrip import parse_incremental, qualify
from verify_compact_local_roundtrip import parse_matrix

ROOT = Path(__file__).resolve().parents[1] / "benchmarks"
FILES = {
    name: ROOT / f"compact-incremental-roundtrip-{suffix}-20261202.txt"
    for name, suffix in (
        ("linux", "linux"),
        ("windows", "windows"),
        ("linux_repeat", "linux-repeat"),
        ("windows_repeat", "windows-repeat"),
    )
}


class IncrementalEvidenceTests(unittest.TestCase):
    def test_recorded_cross_platform_repeats(self):
        report = qualify(**FILES)
        self.assertTrue(report["all_corpora_matched"])
        self.assertEqual(report["total_checked_pixels"], 2256076800)
        self.assertEqual(report["total_checked_payload_bytes"], 3265336320)
        self.assertEqual(report["total_timing_samples"], 2048)
        self.assertEqual(len(report["runs"]), 4)
        self.assertFalse(report["application_certified"])
        self.assertFalse(report["performance_certified"])
        self.assertFalse(report["provenance_authenticated"])
        for run in report["runs"].values():
            self.assertEqual(len(run["results"]), 8)

    def test_incremental_and_historical_protocols_are_distinct(self):
        source = FILES["linux"].read_text(encoding="utf-8-sig")
        with self.assertRaises(ValueError):
            parse_matrix(source)
        historical = ROOT / "compact-local-roundtrip-matrix-linux-20261202.txt"
        with self.assertRaises(ValueError):
            parse_incremental(historical.read_text(encoding="utf-8-sig"))

    def test_duplicate_measurements_with_different_envelope_are_rejected(self):
        source = FILES["linux"].read_text(encoding="utf-8-sig")
        with tempfile.TemporaryDirectory() as directory:
            altered = Path(directory) / "duplicate.txt"
            altered.write_bytes(("\ufeff" + source.replace("\n", "\r\n")).encode("utf-8"))
            with self.assertRaisesRegex(ValueError, "duplicate"):
                qualify(linux=FILES["linux"], linux_repeat=altered)

    def test_repeat_requires_initial_measurement(self):
        with self.assertRaisesRegex(ValueError, "repeat without"):
            qualify(linux_repeat=FILES["linux_repeat"])

    def test_wrong_identity_and_guard_failure(self):
        source = FILES["linux"].read_text(encoding="utf-8-sig")
        for altered in (
            source.replace("compact_incremental_local_roundtrip_matrix", "wrong_test", 1),
            source.replace("guards=true", "guards=false", 1),
            source.replace("trial=0 image=0 arm=1", "trial=0 image=0 arm=0", 1),
        ):
            with self.assertRaises(ValueError):
                parse_incremental(altered)

    def test_corpus_mismatch(self):
        import re
        source = FILES["windows"].read_text(encoding="utf-8-sig")
        altered = re.sub(r"fingerprint=[0-9a-f]{16}", "fingerprint=0000000000000000",
                         source, count=1)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "wrong.txt"
            path.write_text(altered, encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "corpus"):
                qualify(linux=FILES["linux"], windows=path)


if __name__ == "__main__":
    unittest.main()
