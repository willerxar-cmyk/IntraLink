"""Regression checks based on the recorded local image matrix, not hardware simulations."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile
import unittest

from verify_compact_image_matrix import parse_matrix, qualify, summarize


ROOT = Path(__file__).resolve().parents[1]
LOG = ROOT / "benchmarks/compact-combined-image-matrix-linux-20261202.txt"


class ImageMatrixTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw = LOG.read_text(encoding="utf-8")

    def test_recorded_matrix_reconciles(self):
        report = summarize(parse_matrix(self.raw))
        self.assertEqual(report["cases"], 16)
        self.assertEqual(report["distinct_workloads"], 8)
        self.assertEqual(report["timing_samples"], 256)
        self.assertEqual(report["checked_pixels"], 863598464)
        self.assertEqual(report["checked_payload_bytes"], 837429304)
        self.assertFalse(report["application_certified"])
        row = report["results"]["combined/1920x1080/Mixed"]
        self.assertEqual(row["fingerprint"], "002a8771fe1ffb49")
        self.assertAlmostEqual(row["arms"]["3"]["change_percent"], -42.76, places=1)

    def test_missing_duplicate_and_reordered_records(self):
        lines = self.raw.splitlines()
        i = next(i for i, line in enumerate(lines) if line.startswith("COMPACT_MULTIBIT_IMAGE suite="))
        variants = [
            lines[:i] + lines[i+1:],
            lines[:i] + [lines[i]] + lines[i:],
            lines[:i] + [lines[i+1], lines[i]] + lines[i+2:],
        ]
        for variant in variants:
            with self.subTest(length=len(variant)):
                with self.assertRaises(ValueError):
                    parse_matrix("\n".join(variant))

    def test_invalid_numbers_and_inconsistent_summaries(self):
        for old, new in [
            ("median_ms=4.144", "median_ms=4.244"),
            ("max_trial_ms=4.782", "max_trial_ms=1.000"),
            ("frames_per_trial=4", "frames_per_trial=3"),
            ("ms=[4.72987,", "ms=[NaN,"),
            ("ms=[4.72987,", "ms=[true,"),
            ("ms=[4.72987,", "ms=[-4.72987,"),
            ("ms=[4.72987,", "ms=[4.72987, 1,"),
            (" arm=0 ms=", " arm=7 ms="),
        ]:
            with self.subTest(new=new):
                self.assertIn(old, self.raw)
                with self.assertRaises(ValueError):
                    parse_matrix(self.raw.replace(old,new,1))

    def test_bad_corpus_and_completion_fail(self):
        for old,new in [
            ("pixels=33177600", "pixels=33177601"),
            ("bytes=4375680", "bytes=0"),
            ("bytes=4375680", "bytes=4375681"),
            ("bytes=4375680", "bytes=999999999"),
            ("exact_bytes=true", "exact_bytes=false"),
            ("exact_pixels=true", "exact_pixels=false"),
            ("fingerprint=60e41812e180ac18", "fingerprint=60e41812e180ac19"),
            ("pattern=Colors2", "pattern=Other"),
            ("1 passed; 0 failed", "0 passed; 1 failed"),
            ("CHILD_EXIT=0", "CHILD_EXIT=1"),
            ("test result: ok.", "test result: FAILED."),
        ]:
            with self.subTest(new=new):
                self.assertIn(old,self.raw)
                with self.assertRaises(ValueError):
                    parse_matrix(self.raw.replace(old,new,1))
        with self.assertRaises(ValueError):
            parse_matrix(self.raw.split("test result: ok.")[0])

    def test_single_log_never_claims_pair_or_certification(self):
        report = qualify(linux=LOG)
        self.assertEqual(report["platforms_present"], ["linux"])
        self.assertFalse(report["cross_platform_corpus_matched"])
        self.assertFalse(report["provenance_authenticated"])
        self.assertFalse(report["application_certified"])
        self.assertEqual(report["total_checked_pixels"], 863598464)

    def test_duplicate_logs_and_cross_platform_mismatch_fail(self):
        with self.assertRaises(ValueError):
            qualify(linux=LOG,windows=LOG)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/"different.txt"
            # Synthetic mutations test comparison logic, not Windows results.
            path.write_text(self.raw.replace("fingerprint=60e41812e180ac18",
                "fingerprint=60e41812e180ac19"),encoding="utf-8")
            with self.assertRaises(ValueError):
                qualify(linux=LOG, windows=path)
            path.write_text(self.raw.replace("bytes=4375680", "bytes=4375684"),
                encoding="utf-8")
            with self.assertRaises(ValueError):
                qualify(linux=LOG,windows=path)

    def test_reencoded_duplicate_measurements_are_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/"reencoded.txt"
            path.write_bytes(self.raw.replace("\n", "\r\n").encode("utf-8-sig"))
            with self.assertRaises(ValueError):
                qualify(linux=LOG,windows=path)

    def test_pair_accepts_distinct_consistent_evidence_structure(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/"synthetic-second.txt"
            # Change only timing in a test fixture. It is not a real second run.
            text = self.raw.replace("ms=[4.72987,", "ms=[4.72988,",1)
            path.write_text(text, encoding="utf-8")
            report = qualify(linux=LOG,windows=path)
            self.assertTrue(report["cross_platform_corpus_matched"])
            self.assertEqual(report["total_checked_pixels"], 2*863598464)
            self.assertFalse(report["provenance_authenticated"])
            self.assertFalse(report["application_certified"])

    def test_cli_success_and_invalid_evidence(self):
        script = ROOT / "tools/verify_compact_image_matrix.py"
        result = subprocess.run([sys.executable,"-B",str(script),"--linux",str(LOG)],
                                capture_output=True,text=True,check=False)
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(json.loads(result.stdout)["platforms_present"],["linux"])
        result = subprocess.run([sys.executable,"-B",str(script),"--linux",str(LOG),
                                 "--windows",str(LOG)],capture_output=True,text=True,check=False)
        self.assertEqual(result.returncode,1)
        self.assertIn("IMAGE_MATRIX_VERIFY_FAILED",result.stderr)


if __name__ == "__main__":
    unittest.main()
