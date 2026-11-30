import importlib.util
import math
import unittest
from pathlib import Path


SPEC = importlib.util.spec_from_file_location(
    "temporal_quality_compare", Path(__file__).with_name("temporal_quality_compare.py"),
)
quality = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(quality)


class TemporalQualityCompareTests(unittest.TestCase):
    def test_cli_defaults_preserve_existing_sweep_and_preset(self):
        args = quality.build_parser().parse_args(["--output", "report.json"])
        self.assertIsNone(args.qps)
        self.assertEqual(args.preset, "ultrafast")
        self.assertFalse(args.compare_historic_jpeg_q75)
        self.assertEqual(tuple(args.qps or quality.QPS), (18, 12, 0))

    def test_cli_accepts_only_qualified_qps_and_presets(self):
        parser = quality.build_parser()
        args = parser.parse_args([
            "--output", "report.json", "--qp", "24", "--qp", "42",
            "--preset", "fast", "--compare-historic-jpeg-q75",
        ])
        self.assertEqual(args.qps, [24, 42])
        self.assertEqual(args.preset, "fast")
        self.assertTrue(args.compare_historic_jpeg_q75)
        with self.assertRaises(SystemExit):
            parser.parse_args(["--output", "report.json", "--qp", "23"])
        with self.assertRaises(SystemExit):
            parser.parse_args(["--output", "report.json", "--preset", "medium"])

    def test_historic_jpeg_comparison_requires_both_tolerances(self):
        matching = quality.historic_jpeg_q75_comparison(29.4224, 31034970)
        self.assertEqual(matching["status"], "equal_within_tolerance")
        self.assertTrue(matching["equal_within_tolerance"])
        self.assertEqual(matching["actual"]["payload_bytes"], 31034970)

        different = quality.historic_jpeg_q75_comparison(29.423, 31034971)
        self.assertEqual(different["status"], "not_equal")
        self.assertFalse(different["equal_within_tolerance"])

        lossless = quality.historic_jpeg_q75_comparison("inf", 31034970)
        self.assertEqual(lossless["status"], "not_equal")

    def test_exact_rgb_is_infinite_psnr_and_zero_mae(self):
        state = quality.metric_state()
        quality.observe_rgb(state, bytes((1, 2, 3, 4, 5, 6)), bytes((1, 2, 3, 4, 5, 6)))
        metrics = quality.complete_metrics(state)
        self.assertEqual(metrics["rgb_psnr_db"], "inf")
        self.assertEqual(metrics["rgb_mae"], 0)

    def test_rgb_metrics_keep_channels_separate(self):
        state = quality.metric_state()
        quality.observe_rgb(state, bytes((0, 10, 20)), bytes((3, 10, 16)))
        metrics = quality.complete_metrics(state)
        self.assertEqual(metrics["rgb_mae"], 7 / 3)
        self.assertEqual(metrics["rgb_channel_mae"], {"r": 3, "g": 0, "b": 4})
        self.assertTrue(math.isfinite(metrics["rgb_psnr_db"]))


if __name__ == "__main__":
    unittest.main()
