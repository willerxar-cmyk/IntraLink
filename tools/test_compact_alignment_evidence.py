"""Tests for the reported alignment and capacity of local generated canvases."""
import unittest

from qualify_compact_pair import verify_aligned_canvas
from test_verify_compact_endurance import fixture
from verify_compact_endurance import SCENES, parse_endurance


def aligned_log():
    lines = fixture(()).splitlines()
    result = []
    for line in lines:
        if line.startswith("COMPACT_ENDURANCE scene="):
            scene = line.split()[1]
            result.append(f"COMPACT_ENDURANCE_ALLOCATION {scene} aligned=true "
                          "canvas_offset_mod64=0 canvas_capacity_bytes=8294460")
        result.append(line)
    return "\n".join(result)


class AlignmentEvidenceTests(unittest.TestCase):
    def test_complete_markers_match_the_endurance_corpus(self):
        data = aligned_log()
        result = verify_aligned_canvas(data, parse_endurance(data))
        self.assertEqual(tuple(result), SCENES)
        self.assertEqual(result["DensePalette"]["canvas_capacity_bytes"], 8294460)
        self.assertEqual(result["DensePalette"]["padding_capacity_bytes"], 60)

    def test_missing_alignment_markers_fail(self):
        with self.assertRaises(ValueError):
            verify_aligned_canvas(fixture(()), parse_endurance(fixture(())))

    def test_unaligned_false_or_impossible_capacity_fails(self):
        for old, new in [("aligned=true", "aligned=false"),
                         ("canvas_offset_mod64=0", "canvas_offset_mod64=16"),
                         ("canvas_capacity_bytes=8294460", "canvas_capacity_bytes=4"),
                         ("canvas_capacity_bytes=8294460", "canvas_capacity_bytes=50000000")]:
            with self.subTest(new=new):
                data = aligned_log().replace(old, new, 1)
                with self.assertRaises(ValueError):
                    verify_aligned_canvas(data, parse_endurance(data))

    def test_duplicate_or_reordered_marker_fails(self):
        data = aligned_log()
        marker = next(line for line in data.splitlines() if "COMPACT_ENDURANCE_ALLOCATION" in line)
        duplicate = data.replace(marker, marker + "\n" + marker, 1)
        with self.assertRaises(ValueError):
            verify_aligned_canvas(duplicate, parse_endurance(duplicate))
        reordered = data.replace("ALLOCATION scene=Ui ", "ALLOCATION scene=Mixed ", 1)
        with self.assertRaises(ValueError):
            verify_aligned_canvas(reordered, parse_endurance(reordered))


if __name__ == "__main__":
    unittest.main()
