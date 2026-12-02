"""Regression tests for historical local codec evidence consolidation."""
from pathlib import Path
import json
import shutil
import subprocess
import sys
import tempfile
import unittest

from qualify_compact_pair import qualify
from summarize_compact_evidence import COHORTS, build_report, manifest_digest


ROOT = Path(__file__).resolve().parents[1]
BENCH = ROOT / "benchmarks"
PAIR = {
    "linux": BENCH / "compact-single-fill-direct-endurance-linux-20261202.txt",
    "windows": BENCH / "compact-single-fill-direct-endurance-windows-20261202.txt",
    "reference_linux": BENCH / "compact-aligned-canvas-endurance-linux-20261201.txt",
    "reference_windows": BENCH / "compact-aligned-canvas-endurance-windows-20261201.txt",
}


class DirectInitializationTests(unittest.TestCase):
    def test_recorded_pair_reports_direct_initialization_without_certifying_application(self):
        report = qualify(**PAIR, require_direct_aligned=True)
        self.assertTrue(report["aligned_canvas_evidence_required"])
        self.assertTrue(report["direct_aligned_evidence_required"])
        self.assertFalse(report["codec_gate_passed"])
        self.assertTrue(report["local_trial_gate_passed"])
        self.assertFalse(report["source_codec_gate_passed"])
        self.assertFalse(report["application_certified"])
        for platform in report["platforms"].values():
            self.assertEqual(len(platform["reported_initialization_mode"]), 7)
            self.assertEqual(set(platform["reported_initialization_mode"].values()),
                             {"DirectAligned"})

    def test_missing_incorrect_duplicate_or_reordered_initialization_fails(self):
        data = PAIR["linux"].read_text(encoding="utf-8")
        marker = "COMPACT_ENDURANCE_INIT scene=Mixed mode=DirectAligned"
        self.assertIn(marker, data)
        changes = (
            data.replace(marker + "\n", "", 1),
            data.replace(marker, marker.replace("DirectAligned", "CopyAligned"), 1),
            data.replace(marker, marker + "\n" + marker, 1),
            data.replace(marker, marker.replace("scene=Mixed", "scene=Ui"), 1),
            data.replace(marker, marker + " extra=true", 1),
        )
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "altered.txt"
            for altered in changes:
                with self.subTest(length=len(altered)):
                    path.write_text(altered, encoding="utf-8")
                    with self.assertRaises(ValueError):
                        qualify(**{**PAIR, "linux": path}, require_direct_aligned=True)

    def test_direct_mode_requires_actual_alignment(self):
        data = PAIR["linux"].read_text(encoding="utf-8")
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "unaligned.txt"
            path.write_text(data.replace("canvas_offset_mod64=0",
                                         "canvas_offset_mod64=16", 1),
                            encoding="utf-8")
            with self.assertRaises(ValueError):
                qualify(**{**PAIR, "linux": path}, require_direct_aligned=True)

    def test_direct_mode_cli_preserves_strict_gate(self):
        script = ROOT / "tools/qualify_compact_pair.py"
        args = [sys.executable, "-B", str(script), "--require-direct-aligned"]
        for label, path in PAIR.items():
            args.extend(("--" + label.replace("_", "-"), str(path)))
        strict = subprocess.run(args, capture_output=True, text=True, check=False)
        self.assertEqual(strict.returncode, 2, strict.stderr)
        trial = subprocess.run(args + ["--profile", "local-trial"],
                               capture_output=True, text=True, check=False)
        self.assertEqual(trial.returncode, 0, trial.stderr)
        self.assertFalse(json.loads(trial.stdout)["codec_gate_passed"])


class ConsolidationTests(unittest.TestCase):
    def test_complete_historical_evidence_is_not_a_single_binary_qualification(self):
        report = build_report(BENCH)
        self.assertTrue(report["all_selected_evidence_reconciled"])
        self.assertEqual(len(report["evidence_files"]), 12)
        self.assertEqual(len(report["cohorts"]), 4)
        self.assertEqual(report["evidence_set_sha256"],
                         manifest_digest(report["evidence_files"]))
        for key in ("single_binary_qualified", "application_certified",
                    "performance_certified", "provenance_authenticated"):
            self.assertFalse(report[key])
        self.assertNotIn("total_checked_pixels", report)
        self.assertEqual(report["historical_deadline_results"], {
            "strict_codec_gate_passed": False,
            "bounded_local_trial_gate_passed": True,
            "source_and_codec_gate_passed": False,
        })

    def test_each_cohort_retains_its_own_measurements(self):
        cohorts = build_report(BENCH)["cohorts"]
        self.assertEqual(cohorts["image_encoding"]["total_checked_pixels"], 1727196928)
        self.assertEqual(cohorts["uniform_expansion"]["total_checked_pixels"], 5190451200)
        self.assertEqual(cohorts["mixed_expansion"]["total_checked_pixels"], 2323613760)
        self.assertEqual(cohorts["historical_endurance"]["checked_pixels"], 34865510400)
        self.assertEqual(cohorts["historical_endurance"]["platforms"]["linux"]["codec_misses"], 1)

    def test_missing_and_duplicate_evidence_are_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for names in COHORTS.values():
                for name in names.values():
                    shutil.copyfile(BENCH / name, root / name)
            missing = root / COHORTS["mixed_expansion"]["repeat_windows"]
            missing.unlink()
            with self.assertRaises(OSError):
                build_report(root)
            shutil.copyfile(BENCH / COHORTS["mixed_expansion"]["windows"], missing)
            with self.assertRaisesRegex(ValueError, "duplicate"):
                build_report(root)

    def test_fingerprint_disagreement_is_not_hidden_by_aggregation(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for names in COHORTS.values():
                for name in names.values():
                    shutil.copyfile(BENCH / name, root / name)
            path = root / COHORTS["mixed_expansion"]["repeat_windows"]
            data = path.read_text(encoding="utf-8")
            path.write_text(data.replace("fingerprint=81dd33b80ac735f6",
                                        "fingerprint=0000000000000000", 1),
                            encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "corpus mismatch"):
                build_report(root)

    def test_cli_requires_existing_evidence_and_reconciles_historical_logs(self):
        script = ROOT / "tools/summarize_compact_evidence.py"
        result = subprocess.run([sys.executable, "-B", str(script)],
                                capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads(result.stdout)
        self.assertFalse(report["historical_deadline_results"]["strict_codec_gate_passed"])
        with tempfile.TemporaryDirectory() as folder:
            invalid = subprocess.run([sys.executable, "-B", str(script),
                                      "--benchmarks", folder],
                                     capture_output=True, text=True, check=False)
            self.assertEqual(invalid.returncode, 1)
            self.assertIn("COMPACT_EVIDENCE_VERIFY_FAILED", invalid.stderr)


if __name__ == "__main__":
    unittest.main()
