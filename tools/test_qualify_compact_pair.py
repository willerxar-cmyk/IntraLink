"""Tests for a joint local generated-codec deadline gate."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from test_verify_compact_endurance import fixture
from qualify_compact_pair import qualify


class PairGateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.logs = {}
        for label in ("windows", "linux", "reference_windows", "reference_linux"):
            self.write(label, fixture(()))

    def write(self, label, content):
        path = self.root / (label + ".txt")
        # Synthetic distinct measurements exercise the parser. Merely
        # changing a platform heading must not count as another run.
        ordinal = ("windows", "linux", "reference_windows", "reference_linux").index(label)
        content = content.replace(
            "phase=compare samples=1200 total_ms=1200.000",
            f"phase=compare samples=1200 total_ms={1200 + ordinal}.000", 1)
        path.write_text(label + "\n" + content + "\n", encoding="utf-8")
        self.logs[label] = path

    def evaluate(self):
        return qualify(**self.logs)

    def test_both_complete_zero_miss_runs_pass(self):
        report = self.evaluate()
        self.assertTrue(report["codec_gate_passed"])
        self.assertTrue(report["source_codec_gate_passed"])
        self.assertEqual(report["checked_pixels"], 34865510400)
        self.assertEqual(report["frames"], 16800)
        self.assertEqual(report["platforms"]["linux"]["codec_misses"], 0)

    def test_one_platform_miss_blocks_global_gate(self):
        self.write("linux", fixture())
        report = self.evaluate()
        self.assertFalse(report["codec_gate_passed"])
        self.assertEqual(report["platforms"]["linux"]["codec_misses"], 2)
        self.assertEqual(report["platforms"]["windows"]["codec_misses"], 0)

    def test_duplicate_platform_evidence_is_rejected(self):
        self.logs["linux"] = self.logs["windows"]
        with self.assertRaisesRegex(ValueError, "distinct"):
            self.evaluate()
        self.logs["linux"] = self.root / "copy.txt"
        self.logs["linux"].write_bytes(self.logs["windows"].read_bytes())
        with self.assertRaisesRegex(ValueError, "distinct"):
            self.evaluate()

    def test_duplicate_parsed_measurements_are_rejected(self):
        original = self.logs["windows"].read_text(encoding="utf-8")
        self.logs["linux"].write_text("Different heading\n" + original,
                                      encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "distinct"):
            self.evaluate()
        self.logs["linux"].write_bytes(original.replace("\n", "\r\n").encode("utf-8-sig"))
        with self.assertRaisesRegex(ValueError, "distinct"):
            self.evaluate()

    def test_reference_mismatch_and_truncated_log_fail_closed(self):
        self.write("reference_linux", fixture(()).replace(
            "fingerprint=0123456789abcdef", "fingerprint=1123456789abcdef", 1))
        with self.assertRaisesRegex(ValueError, "corpus mismatch"):
            self.evaluate()
        self.write("reference_linux", fixture(()))
        self.write("linux", fixture(()).replace("1 passed; 0 failed", "0 passed; 1 failed"))
        with self.assertRaises(ValueError):
            self.evaluate()

    def test_source_codec_gate_is_separate(self):
        self.write("linux", fixture(()).replace("source_codec_on_time=1200",
                                                 "source_codec_on_time=1199")
                   .replace("all_source_codec_on_time_windows=20",
                            "all_source_codec_on_time_windows=19"))
        report = self.evaluate()
        self.assertTrue(report["codec_gate_passed"])
        self.assertFalse(report["source_codec_gate_passed"])

    def test_cli_exit_codes(self):
        script = Path(__file__).with_name("qualify_compact_pair.py")
        args = [sys.executable, "-B", str(script)]
        for key, path in self.logs.items():
            args.extend(["--" + key.replace("_", "-"), str(path)])
        good = subprocess.run(args, capture_output=True, text=True, check=False)
        self.assertEqual(good.returncode, 0, good.stderr)
        self.assertTrue(json.loads(good.stdout)["codec_gate_passed"])
        self.write("linux", fixture())
        failed = subprocess.run(args, capture_output=True, text=True, check=False)
        self.assertEqual(failed.returncode, 2, failed.stderr)
        self.assertFalse(json.loads(failed.stdout)["codec_gate_passed"])
        self.write("linux", "incomplete")
        invalid = subprocess.run(args, capture_output=True, text=True, check=False)
        self.assertEqual(invalid.returncode, 1, invalid.stderr)


if __name__ == "__main__":
    unittest.main()
