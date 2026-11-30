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
