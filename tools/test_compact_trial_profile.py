"""Regression tests for the bounded local codec trial profile."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from qualify_compact_pair import evaluate_trial_profile
from verify_compact_endurance import SCENES


def report_with_misses(misses=0, p99=4.0, maximum=8.0, streak=0):
    scenes = {name: {"codec_misses": 0, "codec_p99_ms": 4.0,
                     "codec_max_ms": 8.0, "longest_codec_miss": 0}
              for name in SCENES}
    scenes["DensePalette"].update(codec_misses=misses, codec_p99_ms=p99,
                                  codec_max_ms=maximum, longest_codec_miss=streak)
    return {"frames": 8400, "codec_misses": misses, "scenes": scenes}


class TrialProfileTests(unittest.TestCase):
    def test_small_bounded_misses_are_accepted(self):
        result = evaluate_trial_profile(report_with_misses(17, 17.278, 18.77, 5))
        self.assertTrue(result["passed"])
        self.assertEqual(result["violations"], [])

    def test_each_scene_and_platform_limit_is_enforced(self):
        result = evaluate_trial_profile(report_with_misses(25, 17.0, 19.0, 5))
        self.assertFalse(result["passed"])
        self.assertTrue(any("DensePalette" in v and "deadline" in v
                            for v in result["violations"]))
        report = report_with_misses(24, 17.0, 19.0, 5)
        for name in ("DenseRuns", "DenseVariedPalette", "Transition"):
            report["scenes"][name]["codec_misses"] = 24
        report["codec_misses"] = 96
        result = evaluate_trial_profile(report)
        self.assertFalse(result["passed"])
        self.assertTrue(any("platform" in v and "deadline" in v
                            for v in result["violations"]))

    def test_tail_and_streak_are_independent_gates(self):
        for p99, maximum, streak, expected in [
            (20.001, 21.0, 1, "p99"),
            (16.0, 33.334, 1, "max"),
            (16.0, 20.0, 7, "streak"),
        ]:
            with self.subTest(expected=expected):
                result = evaluate_trial_profile(report_with_misses(8, p99, maximum, streak))
                self.assertFalse(result["passed"])
                self.assertTrue(any(expected in v for v in result["violations"]))

    def test_threshold_boundaries_are_inclusive(self):
        result = evaluate_trial_profile(report_with_misses(24, 20.0, 33.333, 6))
        self.assertTrue(result["passed"])

    def test_cli_profile_does_not_replace_strict_or_claim_app_readiness(self):
        from test_qualify_compact_pair import PairGateTests
        case = PairGateTests()
        case.setUp()
        self.addCleanup(case.doCleanups)
        from test_verify_compact_endurance import fixture
        case.write("linux", fixture())
        script = Path(__file__).with_name("qualify_compact_pair.py")
        args = [sys.executable, "-B", str(script)]
        for key, path in case.logs.items():
            args.extend(["--" + key.replace("_", "-"), str(path)])
        strict = subprocess.run(args, capture_output=True, text=True, check=False)
        self.assertEqual(strict.returncode, 2, strict.stderr)
        trial = subprocess.run(args + ["--profile", "local-trial"],
                               capture_output=True, text=True, check=False)
        self.assertEqual(trial.returncode, 0, trial.stderr)
        report = json.loads(trial.stdout)
        self.assertFalse(report["codec_gate_passed"])
        self.assertTrue(report["local_trial_gate_passed"])
        self.assertFalse(report["application_certified"])
        self.assertFalse(report["provenance_authenticated"])
        self.assertEqual(report["profile"], "local-trial")
        case.write("linux", "truncated")
        bad = subprocess.run(args + ["--profile", "local-trial"],
                             capture_output=True, text=True, check=False)
        self.assertEqual(bad.returncode, 1, bad.stderr)


if __name__ == "__main__":
    unittest.main()
