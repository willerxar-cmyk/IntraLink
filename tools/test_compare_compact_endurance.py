"""Regression tests for the local endurance comparison and strict deadline gate."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from test_verify_compact_endurance import fixture
from verify_compact_endurance import compare_measurements, parse_endurance


class EnduranceComparisonTests(unittest.TestCase):
    def test_comparison_keeps_signed_deadline_changes_and_both_phase_times(self):
        reference = parse_endurance(fixture())
        candidate = parse_endurance(fixture(()))
        result = compare_measurements(reference, candidate)
        self.assertEqual(result["codec_misses"], {"reference": 2, "candidate": 0, "delta": -2})
        self.assertEqual(result["codec_on_time"], {"reference": 8398, "candidate": 8400, "delta": 2})
        runs = result["scenes"]["DenseRuns"]
        self.assertEqual(runs["all_codec_on_time_windows"], {"reference": 19, "candidate": 20, "delta": 1})
        self.assertEqual(runs["longest_codec_miss"], {"reference": 2, "candidate": 0, "delta": -2})
        self.assertEqual(runs["phases"]["codec"]["max_ms"], {
            "reference": 20.0, "candidate": 4.0, "delta": -16.0, "change_pct": -80.0})
        self.assertEqual(runs["phases"]["encode"]["total_ms"]["delta"], 0.0)
        self.assertEqual(runs["phases"]["apply"]["total_ms"]["delta"], 0.0)
        self.assertEqual(runs["buffer_capacity_bytes"]["delta"], 0)

    def test_compare_refuses_different_corpus(self):
        reference = parse_endurance(fixture())
        changed = fixture().replace("fingerprint=0123456789abcdef",
                                    "fingerprint=1123456789abcdef", 1)
        with self.assertRaisesRegex(ValueError, "corpus mismatch"):
            compare_measurements(reference, parse_endurance(changed))

    def test_zero_reference_time_has_no_percentage(self):
        text = fixture(()).replace("p50_ms=0.500", "p50_ms=0.000")
        reference = parse_endurance(text)
        candidate = parse_endurance(fixture(()))
        value = compare_measurements(reference, candidate)["scenes"]["Ui"]["phases"]["codec"]["p50_ms"]
        self.assertEqual(value["delta"], 0.5)
        self.assertIsNone(value["change_pct"])

    def test_cli_distinguishes_consistency_and_deadline_failure(self):
        script = Path(__file__).with_name("verify_compact_endurance.py")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "log.txt"
            path.write_text(fixture(), encoding="utf-8")
            args = [sys.executable, "-B", str(script), str(path)]
            normal = subprocess.run(args, capture_output=True, text=True, check=False)
            self.assertEqual(normal.returncode, 0, normal.stderr)
            strict = subprocess.run(args + ["--require-zero-codec-misses"],
                                    capture_output=True, text=True, check=False)
            self.assertEqual(strict.returncode, 2, strict.stderr)
            self.assertEqual(json.loads(strict.stdout)["codec_misses"], 2)
            self.assertIn("deadline", strict.stderr.lower())
            path.write_text(fixture(()), encoding="utf-8")
            passed = subprocess.run(args + ["--require-zero-codec-misses"],
                                    capture_output=True, text=True, check=False)
            self.assertEqual(passed.returncode, 0, passed.stderr)
            self.assertEqual(json.loads(passed.stdout)["codec_misses"], 0)

    def test_cli_reference_report_is_optional(self):
        script = Path(__file__).with_name("verify_compact_endurance.py")
        with tempfile.TemporaryDirectory() as directory:
            reference = Path(directory) / "reference.txt"
            candidate = Path(directory) / "candidate.txt"
            reference.write_text(fixture(), encoding="utf-8")
            candidate.write_text(fixture(()), encoding="utf-8")
            result = subprocess.run(
                [sys.executable, "-B", str(script), str(candidate), "--reference", str(reference),
                 "--compare-measurements"], capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
            report = json.loads(result.stdout)
            self.assertTrue(report["reference_matched"])
            self.assertEqual(report["comparison"]["codec_misses"]["delta"], -2)
            missing = subprocess.run(
                [sys.executable, "-B", str(script), str(candidate), "--compare-measurements"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(missing.returncode, 0)


if __name__ == "__main__":
    unittest.main()
