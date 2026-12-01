"""Regression tests for the generated Compact endurance evidence verifier."""
import unittest

from verify_compact_endurance import compare_corpus, parse_endurance, summarize

SCENES = ("Ui", "Mixed", "DenseRuns", "DensePalette", "DenseVariedPalette",
          "HighCardinality", "Transition")


def fixture(misses=(61, 62)):
    lines = ["running 1 test"]
    for scene in SCENES:
        failed = misses if scene == "DenseRuns" else ()
        n = len(failed)
        streak = max((sum(1 for f in failed if start <= f <= start + 1)
                      for start in failed), default=0)
        windows = len({(f - 1) // 60 for f in failed})
        lines.append(
            f"COMPACT_ENDURANCE scene={scene} frames=1200 batch=4 "
            "checked_pixels=2490393600 changed_tiles=1200 payload_bytes=12000 "
            "max_payload=10 fingerprint=0123456789abcdef buffer_capacity_bytes=39922688 "
            "codec_fps=500.000 source_codec_fps=250.000 wall_fps=200.000 wall_ms=6000.000 "
            f"codec_on_time={1200-n} source_codec_on_time={1200-n} "
            f"longest_codec_miss={streak} complete_windows=20 "
            f"all_codec_on_time_windows={20-windows} worst_codec_window_ms=200.000 "
            f"all_source_codec_on_time_windows={20-windows} "
            "worst_source_codec_window_ms=400.000 exact_pixels=true"
        )
        for name, total, maximum in (
            ("source", 2400, 4), ("encode", 1200, 12 if n else 2),
            ("apply", 1200, 8 if n else 2), ("codec", 2400, 20 if n else 4),
            ("source_codec", 4800, 24 if n else 8), ("compare", 1200, 2),
        ):
            lines.append(
                f"COMPACT_ENDURANCE_PHASE scene={scene} phase={name} samples=1200 "
                f"total_ms={total:.3f} p50_ms=0.500 p95_ms=0.900 "
                f"p99_ms=1.000 p999_ms={maximum:.3f} max_ms={maximum:.3f}"
            )
        for frame in failed:
            lines.append(
                f"COMPACT_ENDURANCE_MISS scene={scene} active_scene={scene} frame={frame} "
                "encode_ns=12000000 apply_ns=8000000 codec_ns=20000000 "
                "source_ns=4000000 compare_ns=1000000 limit_ns=16666667"
            )
    lines.append("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 237 filtered out; finished in 1.00s")
    return "\n".join(lines)


class EnduranceEvidenceTests(unittest.TestCase):
    def test_complete_corpus_and_miss_attribution(self):
        run = parse_endurance(fixture())
        report = summarize(run)
        self.assertEqual(report["frames"], 8400)
        self.assertEqual(report["codec_misses"], 2)
        self.assertEqual(report["checked_pixels"], 17432755200)
        self.assertEqual(report["miss_attribution"]["encode_dominant"], 2)
        self.assertEqual(report["miss_attribution"]["neither_phase_alone_over_budget"], 2)

    def test_no_misses_is_valid(self):
        self.assertEqual(summarize(parse_endurance(fixture(())))["codec_misses"], 0)

    def test_missing_or_duplicate_miss_is_rejected(self):
        original = fixture()
        line = next(s for s in original.splitlines() if "frame=61 " in s)
        for altered in (original.replace(line + "\n", ""),
                        original.replace(line, line + "\n" + line)):
            with self.subTest(altered=altered.count("COMPACT_ENDURANCE_MISS")):
                with self.assertRaises(ValueError):
                    parse_endurance(altered)

    def test_wrong_phase_sum_or_deadline_is_rejected(self):
        original = fixture()
        for old, new in (("codec_ns=20000000", "codec_ns=20000001"),
                         ("limit_ns=16666667", "limit_ns=20000000")):
            with self.subTest(field=old):
                with self.assertRaises(ValueError):
                    parse_endurance(original.replace(old, new, 1))

    def test_summary_streak_and_window_counts_are_reconciled(self):
        original = fixture()
        for old, new in (("longest_codec_miss=2", "longest_codec_miss=1"),
                         ("all_codec_on_time_windows=19", "all_codec_on_time_windows=20")):
            with self.subTest(field=old):
                with self.assertRaises(ValueError):
                    parse_endurance(original.replace(old, new, 1))

    def test_phase_totals_and_percentile_order_are_reconciled(self):
        original = fixture()
        for old, new in (("total_ms=2400.000", "total_ms=2401.000"),
                         ("p95_ms=0.900", "p95_ms=0.100")):
            with self.subTest(field=old):
                with self.assertRaises(ValueError):
                    parse_endurance(original.replace(old, new, 1))

    def test_incomplete_or_failed_run_is_rejected(self):
        original = fixture()
        for altered in (original.replace("1 passed; 0 failed", "0 passed; 1 failed"),
                        original.replace("scene=Transition frames=1200", "scene=Unknown frames=1200"),
                        original.replace("exact_pixels=true", "exact_pixels=false", 1)):
            with self.assertRaises(ValueError):
                parse_endurance(altered)

    def test_timing_changes_do_not_change_corpus_identity(self):
        compare_corpus(parse_endurance(fixture()), parse_endurance(fixture(())))

    def test_corpus_mismatch_is_rejected(self):
        original = fixture()
        altered = original.replace("fingerprint=0123456789abcdef",
                                   "fingerprint=1123456789abcdef", 1)
        with self.assertRaises(ValueError):
            compare_corpus(parse_endurance(original), parse_endurance(altered))


if __name__ == "__main__":
    unittest.main()
