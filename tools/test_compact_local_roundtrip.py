"""Regression tests for the offline generated-image roundtrip evidence."""
from pathlib import Path
import re
import tempfile
import unittest

from verify_compact_local_roundtrip import parse_matrix, qualify

BENCH = Path(__file__).resolve().parents[1] / "benchmarks"
LINUX = BENCH / "compact-local-roundtrip-matrix-linux-20261202.txt"
WINDOWS = BENCH / "compact-local-roundtrip-matrix-windows-20261202.txt"


class RoundtripEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.log = LINUX.read_text(encoding="utf-8-sig")

    def test_recorded_pair(self):
        report = qualify(linux=LINUX, windows=WINDOWS)
        self.assertEqual(report["total_checked_pixels"], 796262400)
        self.assertEqual(report["total_checked_payload_bytes"], 637340160)
        self.assertEqual(report["total_timing_samples"], 768)
        self.assertTrue(report["cross_platform_corpus_matched"])
        for key in ("application_certified", "performance_certified",
                    "provenance_authenticated"):
            self.assertFalse(report[key])
        for platform in report["platforms"].values():
            self.assertEqual(len(platform["results"]), 6)
            row = platform["results"]["1920x1080/Mixed"]
            self.assertEqual(len(row["samples_ns"]), 16)
            self.assertEqual(row["phases"]["pair"]["candidate"]["count"], 16)
            comparison = row["phases"]["pair"]["candidate_vs_encoder_only"]
            self.assertEqual(comparison["count"], 16)
            self.assertEqual(len(comparison["paired_change_percent"]), 16)
            worst = row["candidate_worst_pair"]
            sample = row["samples_ns"][worst["trial"] * 4 + worst["image"]][3]
            self.assertEqual(sample[2], worst["pair_ns"])
            self.assertEqual(sample[0] + sample[1], worst["pair_ns"])

    def test_phase_sum_and_positive_time(self):
        for replacement in ("encode_ns=0", "encode_ns=1"):
            with self.subTest(replacement=replacement):
                altered = re.sub(r"encode_ns=\d+", replacement, self.log, count=1)
                with self.assertRaises(ValueError):
                    parse_matrix(altered)

    def test_identity_and_missing_sample(self):
        for altered in (
            self.log.replace("image=0 arm=1", "image=0 arm=0", 1),
            re.sub(r"^COMPACT_LOCAL_ROUNDTRIP_SAMPLE.*\n", "", self.log,
                   count=1, flags=re.MULTILINE),
            self.log.replace("trials=4 bytes=", "trials=3 bytes=", 1),
        ):
            with self.assertRaises(ValueError):
                parse_matrix(altered)

    def test_counts_and_guard_failure(self):
        for altered in (
            self.log.replace("pixels=33177600", "pixels=33177601", 1),
            self.log.replace("bytes=4375680", "bytes=4375681", 1),
            self.log.replace("output_capacity_sum=24883200", "output_capacity_sum=1", 1),
            self.log.replace("guards=true", "guards=false", 1),
            self.log.replace("capacity_stable=true", "capacity_stable=false", 1),
        ):
            with self.assertRaises(ValueError):
                parse_matrix(altered)

    def test_reject_duplicate_measurements_with_different_envelope(self):
        with tempfile.TemporaryDirectory() as folder:
            other = Path(folder) / "copy.txt"
            other.write_bytes(("\ufeff" + self.log.replace("\n", "\r\n")).encode("utf-8"))
            with self.assertRaisesRegex(ValueError, "duplicate"):
                qualify(linux=LINUX, windows=other)

    def test_mismatched_corpus(self):
        with tempfile.TemporaryDirectory() as folder:
            other = Path(folder) / "altered.txt"
            other.write_text(WINDOWS.read_text(encoding="utf-8-sig").replace(
                "fingerprint=f44578ffe4bdcd1a", "fingerprint=0000000000000000", 1),
                encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "corpus"):
                qualify(linux=LINUX, windows=other)

    def test_failed_completion(self):
        with self.assertRaises(ValueError):
            parse_matrix(self.log.replace("test result: ok.", "test result: FAILED.", 1))
        with self.assertRaises(ValueError):
            parse_matrix(self.log.replace("CHILD_EXIT=0", "CHILD_EXIT=1", 1))


if __name__ == "__main__":
    unittest.main()
