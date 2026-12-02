"""Regression checks against the four recorded local mixed expansion runs."""
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import unittest

from verify_compact_mixed_expansion import parse_matrix, qualify, summarize


ROOT = Path(__file__).resolve().parents[1]
BENCH = ROOT / "benchmarks"
INPUTS = {
    "linux": BENCH / "compact-mixed-expansion-matrix-linux-20261202.txt",
    "windows": BENCH / "compact-mixed-expansion-matrix-windows-20261202.txt",
    "repeat_linux": BENCH / "compact-mixed-expansion-repeat-linux-20261202.txt",
    "repeat_windows": BENCH / "compact-mixed-expansion-repeat-windows-20261202.txt",
}


class MixedExpansionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw = INPUTS["linux"].read_text(encoding="utf-8")

    def test_recorded_runs_reconcile(self):
        result = qualify(**INPUTS)
        self.assertEqual(result["runs_present"], list(INPUTS))
        self.assertTrue(result["cross_platform_corpus_matched"])
        self.assertEqual(result["total_checked_pixels"], 2323613760)
        self.assertEqual(result["total_checked_bytes"], 814497600)
        self.assertEqual(result["total_timed_tile_decodes"], 8847360)
        self.assertEqual(result["total_timing_samples"], 1152)
        for run in result["runs"].values():
            self.assertEqual(run["cases"], 6)
            self.assertEqual(run["timing_samples"], 288)
        for key in ("application_certified", "performance_certified", "provenance_authenticated"):
            self.assertFalse(result[key])

    def test_paired_statistics_and_outlier_retention(self):
        matrix = parse_matrix(self.raw)
        row = summarize(matrix)["results"]["partial"]
        raw = matrix["partial"]["times"]
        changes = [100 * (c / ((a + b) / 2) - 1) for a, b, c, _ in raw]
        self.assertEqual(row["trial_totals_ns"], raw)
        self.assertEqual(row["methods"]["all"]["median_paired_change_percent"],
                         statistics.median(changes))
        self.assertAlmostEqual(row["methods"]["all"]["max_change_percent"], 58.54, places=2)
        result = qualify(**INPUTS)
        comparison = result["same_platform_repeats"]["linux"]["partial"]["all"]
        self.assertEqual(comparison["trials"], 24)
        self.assertEqual(comparison["faster_than_both_trials"], 21)
        self.assertAlmostEqual(comparison["max_change_percent"], 58.54, places=2)

    def test_missing_duplicate_and_reordered_records(self):
        lines = self.raw.splitlines()
        index = next(i for i, line in enumerate(lines)
                     if line.startswith("COMPACT_MIXED_EXPANSION_TRIAL "))
        for variant in (
            lines[:index] + lines[index+1:],
            lines[:index] + [lines[index]] + lines[index:],
            lines[:index] + [lines[index+1], lines[index]] + lines[index+2:],
        ):
            with self.assertRaises(ValueError):
                parse_matrix("\n".join(variant))

    def test_invalid_durations_and_trial_identity(self):
        for pattern, replacement in (
            (r"a0_ns=\d+", "a0_ns=0"),
            (r"a1_ns=\d+", "a1_ns=-1"),
            (r"all_ns=\d+", "all_ns=NaN"),
            (r"conservative_ns=\d+", "conservative_ns=3600000000001"),
            (r"trial=0", "trial=12"),
            (r"tiles_per_arm=7680", "tiles_per_arm=7681"),
            (r"mix=binary ", "mix=unknown "),
        ):
            with self.subTest(pattern=pattern):
                changed, count = re.subn(pattern, replacement, self.raw, count=1)
                self.assertEqual(count, 1)
                with self.assertRaises(ValueError):
                    parse_matrix(changed)

    def test_impossible_counts_and_distribution_are_rejected(self):
        for old, new in (
            ("bytes=16552320", "bytes=16552321"),
            ("bytes=16552320", "bytes=240"),
            ("checked_pixels=111289680", "checked_pixels=111289681"),
            ("checked_pixels=111289680", "checked_pixels=240"),
            ("binary=368640 two_bit=0 four_bit=0",
             "binary=368400 two_bit=240 four_bit=0"),
            ("binary=228960 two_bit=98400 four_bit=41280",
             "binary=98400 two_bit=228960 four_bit=41280"),
            ("binary=52320 two_bit=101520 four_bit=214800",
             "binary=52560 two_bit=101280 four_bit=214800"),
        ):
            with self.subTest(new=new):
                self.assertIn(old, self.raw)
                with self.assertRaises(ValueError):
                    parse_matrix(self.raw.replace(old, new, 1))

    def test_failed_checks_and_completion(self):
        for old, new in (
            ("trials=12", "trials=11"),
            ("batches=120", "batches=119"),
            ("exact_pixels=true", "exact_pixels=false"),
            ("guards=true", "guards=false"),
            ("balanced=true", "balanced=false"),
            ("CHILD_EXIT=0", "CHILD_EXIT=1"),
            ("1 passed; 0 failed", "0 passed; 1 failed"),
        ):
            with self.subTest(new=new):
                self.assertIn(old, self.raw)
                with self.assertRaises(ValueError):
                    parse_matrix(self.raw.replace(old, new, 1))
        with self.assertRaises(ValueError):
            parse_matrix(self.raw.split("test result: ok.")[0])

    def test_duplicate_or_reencoded_run_is_not_independent(self):
        with self.assertRaises(ValueError):
            qualify(linux=INPUTS["linux"], repeat_linux=INPUTS["linux"])
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "duplicate.txt"
            path.write_bytes(self.raw.replace("\n", "\r\n").encode("utf-8-sig"))
            with self.assertRaises(ValueError):
                qualify(linux=INPUTS["linux"], repeat_linux=path)

    def test_fingerprint_or_count_mismatch_between_runs(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "altered.txt"
            source = INPUTS["repeat_linux"].read_text(encoding="utf-8")
            for old, new in (
                ("fingerprint=81dd33b80ac735f6", "fingerprint=0000000000000000"),
                ("bytes=16552320", "bytes=16552560"),
            ):
                path.write_text(source.replace(old, new, 1), encoding="utf-8")
                with self.assertRaises(ValueError):
                    qualify(linux=INPUTS["linux"], repeat_linux=path)

    def test_missing_initial_run_and_single_platform(self):
        with self.assertRaises(ValueError):
            qualify(repeat_linux=INPUTS["repeat_linux"])
        report = qualify(linux=INPUTS["linux"])
        self.assertFalse(report["cross_platform_corpus_matched"])
        self.assertEqual(report["runs_present"], ["linux"])
        self.assertEqual(report["same_platform_repeats"], {})

    def test_cli(self):
        script = ROOT / "tools/verify_compact_mixed_expansion.py"
        args = [sys.executable, "-B", str(script)]
        invalid = subprocess.run(args, capture_output=True, text=True, check=False)
        self.assertEqual(invalid.returncode, 1)
        self.assertIn("MIXED_EXPANSION_VERIFY_FAILED", invalid.stderr)
        for key, path in INPUTS.items():
            args.extend(("--" + key.replace("_", "-"), str(path)))
        valid = subprocess.run(args, capture_output=True, text=True, check=False)
        self.assertEqual(valid.returncode, 0, valid.stderr)
        self.assertEqual(json.loads(valid.stdout)["total_timing_samples"], 1152)


if __name__ == "__main__":
    unittest.main()
