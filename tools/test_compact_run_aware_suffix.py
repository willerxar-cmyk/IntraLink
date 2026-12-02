"""Regression checks for recorded run-aware suffix qualification."""
from pathlib import Path
import re
import tempfile
import unittest

from verify_compact_run_aware_suffix import (
    parse_run_tiles, parse_run_images, qualify,
)
from verify_compact_suffix_selection import parse_tiles, parse_images

ROOT = Path(__file__).resolve().parents[1] / "benchmarks"
FILES = {
    kind: [
        ROOT / f"compact-run-aware-{kind}-{platform}{repeat}-20261202.txt"
        for platform in ("linux", "windows") for repeat in ("", "-repeat")
    ]
    for kind in ("tiles", "images")
}


class RunAwareEvidenceTests(unittest.TestCase):
    def test_all_recorded_runs(self):
        for kind, paths in FILES.items():
            report = qualify(kind, paths)
            self.assertEqual(report["arm_definitions"],
                             ["reference", "reference", "suffix128", "run_aware_cached"])
            self.assertFalse(report["application_certified"])
            self.assertFalse(report["performance_certified"])
            self.assertFalse(report["provenance_authenticated"])
            self.assertEqual(len(report["runs"]), 4)
            rows = [row for run in report["runs"] for row in run["cases"].values()]
            self.assertEqual(len(rows), 64 if kind == "tiles" else 20)
            self.assertEqual(sum(row["checked_bytes"] for row in rows),
                             2858622976 if kind == "tiles" else 1384857088)

    def test_historical_suite_cannot_be_relabelled(self):
        for kind, parse in (("tiles", parse_run_tiles), ("images", parse_run_images)):
            source = ROOT / f"compact-suffix-{kind}-linux-20261202.txt"
            with self.assertRaises(ValueError):
                parse(source.read_text(encoding="utf-8-sig"))

    def test_new_suite_cannot_be_parsed_as_historical(self):
        for kind, parse in (("tiles", parse_tiles), ("images", parse_images)):
            with self.assertRaises(ValueError):
                parse(FILES[kind][0].read_text(encoding="utf-8-sig"))

    def test_duplicate_timings_with_changed_envelope_rejected(self):
        for kind, paths in FILES.items():
            source = paths[0].read_text(encoding="utf-8-sig")
            with tempfile.TemporaryDirectory() as directory:
                other = Path(directory) / "copy.txt"
                other.write_bytes(("\ufeff" + source.replace("\n", "\r\n")).encode("utf-8"))
                with self.assertRaisesRegex(ValueError, "duplicate"):
                    qualify(kind, [paths[0], other])

    def test_invalid_timing_and_exact_byte_marker(self):
        for kind, parse in (("tiles", parse_run_tiles), ("images", parse_run_images)):
            source = FILES[kind][0].read_text(encoding="utf-8-sig")
            altered = re.sub(r"median_ms=\d+\.\d{3}", "median_ms=0.000", source, count=1)
            with self.assertRaises(ValueError):
                parse(altered)
            with self.assertRaises(ValueError):
                parse(source.replace("exact_bytes=true", "exact_bytes=false", 1))

    def test_fingerprint_mismatch_is_rejected(self):
        source = FILES["images"][0].read_text(encoding="utf-8-sig")
        altered = re.sub(r"fingerprint=[0-9a-f]{16}", "fingerprint=0000000000000000",
                         source, count=1)
        with tempfile.TemporaryDirectory() as directory:
            other = Path(directory) / "changed.txt"
            other.write_text(altered, encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "corpus"):
                qualify("images", [other, FILES["images"][1]])


if __name__ == "__main__":
    unittest.main()
