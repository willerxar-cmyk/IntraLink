"""Regression checks for local palette-suffix benchmark evidence."""
from pathlib import Path
import re
import tempfile
import unittest

from verify_compact_suffix_selection import parse_tiles, parse_images, qualify

ROOT = Path(__file__).resolve().parents[1] / "benchmarks"
FILES = {
    kind: [
        ROOT / f"compact-suffix-{kind}-{platform}{repeat}-20261202.txt"
        for platform in ("linux", "windows") for repeat in ("", "-repeat")
    ]
    for kind in ("tiles", "images")
}


class SuffixEvidenceTests(unittest.TestCase):
    def test_all_recorded_cohorts(self):
        for kind, paths in FILES.items():
            report = qualify(kind, paths)
            self.assertFalse(report["application_certified"])
            self.assertFalse(report["provenance_authenticated"])
            self.assertEqual(len(report["runs"]), 4)
            rows = [row for run in report["runs"] for row in run["cases"].values()]
            self.assertEqual(len(rows), 52 if kind == "tiles" else 20)
            self.assertEqual(sum(row["checked_bytes"] for row in rows),
                             2618204160 if kind == "tiles" else 1384857088)

    def test_duplicate_samples_are_not_independent(self):
        for kind, paths in FILES.items():
            text = paths[0].read_text(encoding="utf-8-sig")
            with tempfile.TemporaryDirectory() as directory:
                duplicate = Path(directory) / "copy.txt"
                duplicate.write_bytes(("\ufeff" + text.replace("\n", "\r\n")).encode("utf-8"))
                with self.assertRaisesRegex(ValueError, "duplicate"):
                    qualify(kind, [paths[0], duplicate])

    def test_wrong_tile_median(self):
        text = FILES["tiles"][0].read_text(encoding="utf-8-sig")
        changed = re.sub(r"median_ms=\d+\.\d{3}", "median_ms=0.000", text, count=1)
        with self.assertRaisesRegex(ValueError, "median"):
            parse_tiles(changed)

    def test_wrong_image_fingerprint(self):
        text = FILES["images"][0].read_text(encoding="utf-8-sig")
        changed = re.sub(r"fingerprint=[0-9a-f]{16}", "fingerprint=0000000000000000",
                         text, count=1)
        with tempfile.TemporaryDirectory() as directory:
            altered = Path(directory) / "changed.txt"
            altered.write_text(changed, encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "corpus"):
                qualify("images", [altered, FILES["images"][1]])

    def test_missing_or_corrupt_records(self):
        for kind, parse in (("tiles", parse_tiles), ("images", parse_images)):
            text = FILES[kind][0].read_text(encoding="utf-8-sig")
            changed = text.replace("exact_bytes=true", "exact_bytes=false", 1)
            with self.assertRaises(ValueError):
                parse(changed)


if __name__ == "__main__":
    unittest.main()
