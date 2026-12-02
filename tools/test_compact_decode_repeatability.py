"""Regression tests over actual recorded local decoder evidence."""
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import unittest

from verify_compact_decode_repeatability import parse_matrix, qualify, summarize


ROOT = Path(__file__).resolve().parents[1]
LINUX = ROOT / "benchmarks/compact-multibit-repeatability-matrix-linux-20261202.txt"
WINDOWS = ROOT / "benchmarks/compact-multibit-repeatability-matrix-windows-20261202.txt"


class DecodeRepeatabilityTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw = LINUX.read_text(encoding="utf-8")

    def test_actual_pair_reconciles_all_counts_and_fingerprints(self):
        result = qualify(linux=LINUX, windows=WINDOWS)
        self.assertTrue(result["cross_platform_corpus_matched"])
        self.assertEqual(result["total_timed_tile_decodes"], 14745600)
        self.assertEqual(result["total_checked_pixels"], 5190451200)
        self.assertEqual(result["total_checked_bytes"], 1993605120)
        for platform in result["platforms"].values():
            self.assertEqual(platform["cases"], 20)
            self.assertEqual(platform["timing_samples"], 960)
        self.assertFalse(result["performance_certified"])
        self.assertFalse(result["application_certified"])
        self.assertFalse(result["provenance_authenticated"])

    def test_paired_statistics_use_corresponding_trial_references(self):
        matrix = parse_matrix(self.raw)
        row = summarize(matrix)["results"]["1024/4"]
        times = matrix[1024, 4]["times"]
        changes = [100 * (c / ((a + b) / 2) - 1) for a, b, _, c in times]
        lookup = row["methods"]["lookup"]
        self.assertAlmostEqual(lookup["median_paired_change_percent"],
                               statistics.median(changes))
        self.assertEqual(lookup["min_change_percent"], min(changes))
        self.assertEqual(lookup["max_change_percent"], max(changes))
        self.assertEqual(lookup["faster_than_both_trials"],
                         sum(c < min(a, b) for a, b, _, c in times))
        self.assertEqual(lookup["slower_than_both_trials"],
                         sum(c > max(a, b) for a, b, _, c in times))

    def test_missing_duplicate_and_reordered_trials(self):
        lines = self.raw.splitlines()
        index = next(i for i, line in enumerate(lines)
                     if line.startswith("COMPACT_DECODE_REPEAT_TRIAL "))
        for variant in (
            lines[:index] + lines[index+1:],
            lines[:index] + [lines[index]] + lines[index:],
            lines[:index] + [lines[index+1], lines[index]] + lines[index+2:],
        ):
            with self.assertRaises(ValueError):
                parse_matrix("\n".join(variant))

    def test_invalid_trial_durations_and_identity(self):
        for pattern, replacement in (
            (r"a0_ns=\d+", "a0_ns=0"),
            (r"a1_ns=\d+", "a1_ns=-1"),
            (r"explicit_ns=\d+", "explicit_ns=NaN"),
            (r"lookup_ns=\d+", "lookup_ns=3600000000001"),
            (r"trial=0", "trial=12"),
            (r"tiles_per_arm=7680", "tiles_per_arm=7681"),
        ):
            with self.subTest(pattern=pattern):
                changed, count = re.subn(pattern, replacement, self.raw, count=1)
                self.assertEqual(count, 1)
                with self.assertRaises(ValueError):
                    parse_matrix(changed)

    def test_inconsistent_checks_or_failed_execution(self):
        for pattern, replacement in (
            (r"checked_pixels=\d+", "checked_pixels=0"),
            (r"bytes=\d+", "bytes=0"),
            (r"trials=12", "trials=11"),
            (r"batches=120", "batches=119"),
            (r"fingerprint=[0-9a-f]{16}", "fingerprint=invalid"),
            (r"exact_pixels=true", "exact_pixels=false"),
            (r"guards=true", "guards=false"),
            (r"balanced=true", "balanced=false"),
            (r"CHILD_EXIT=0", "CHILD_EXIT=1"),
            (r"1 passed; 0 failed", "0 passed; 1 failed"),
        ):
            with self.subTest(pattern=pattern):
                changed, count = re.subn(pattern, replacement, self.raw, count=1)
                self.assertEqual(count, 1)
                with self.assertRaises(ValueError):
                    parse_matrix(changed)
        with self.assertRaises(ValueError):
            parse_matrix(self.raw.split("test result: ok.")[0])

    def test_single_platform_and_duplicate_evidence(self):
        report = qualify(linux=LINUX)
        self.assertFalse(report["cross_platform_corpus_matched"])
        self.assertEqual(report["platforms_present"], ["linux"])
        self.assertEqual(report["total_checked_pixels"], 2595225600)
        with self.assertRaises(ValueError):
            qualify(linux=LINUX, windows=LINUX)
        with tempfile.TemporaryDirectory() as directory:
            duplicate = Path(directory)/"reencoded.txt"
            duplicate.write_bytes(self.raw.replace("\n", "\r\n").encode("utf-8-sig"))
            with self.assertRaises(ValueError):
                qualify(linux=LINUX, windows=duplicate)

    def test_cross_platform_mismatched_fingerprint(self):
        with tempfile.TemporaryDirectory() as directory:
            altered = Path(directory)/"altered.txt"
            text = WINDOWS.read_text(encoding="utf-8")
            changed, count = re.subn(r"fingerprint=[0-9a-f]{16}",
                                     "fingerprint=0000000000000000", text, count=1)
            self.assertEqual(count,1)
            altered.write_text(changed,encoding="utf-8")
            with self.assertRaises(ValueError):
                qualify(linux=LINUX, windows=altered)

    def test_cli_requires_evidence_and_accepts_recorded_pair(self):
        script = ROOT / "tools/verify_compact_decode_repeatability.py"
        result = subprocess.run([sys.executable,"-B",str(script)], capture_output=True,
                                text=True,check=False)
        self.assertEqual(result.returncode,1)
        self.assertIn("DECODE_REPEAT_VERIFY_FAILED",result.stderr)
        result = subprocess.run([sys.executable,"-B",str(script),"--linux",str(LINUX),
                                 "--windows",str(WINDOWS)],capture_output=True,text=True,check=False)
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertTrue(json.loads(result.stdout)["cross_platform_corpus_matched"])


if __name__ == "__main__":
    unittest.main()
