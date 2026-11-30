import importlib.util
import math
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch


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
        self.assertEqual(quality.QUALIFIED_PRESETS, ("ultrafast", "veryfast", "fast"))
        self.assertFalse(args.compare_historic_jpeg_q75)
        self.assertEqual(tuple(args.qps or quality.QPS), (18, 12, 0))

    def test_cli_accepts_only_qualified_qps_and_presets(self):
        parser = quality.build_parser()
        args = parser.parse_args([
            "--output", "report.json", "--qp", "24", "--qp", "38", "--qp", "39",
            "--qp", "40", "--qp", "41", "--qp", "42",
            "--preset", "fast", "--compare-historic-jpeg-q75",
        ])
        self.assertEqual(args.qps, [24, 38, 39, 40, 41, 42])
        self.assertEqual(args.preset, "fast")
        self.assertTrue(args.compare_historic_jpeg_q75)
        with self.assertRaises(SystemExit):
            parser.parse_args(["--output", "report.json", "--qp", "37"])
        with self.assertRaises(SystemExit):
            parser.parse_args(["--output", "report.json", "--qp", "43"])
        with self.assertRaises(SystemExit):
            parser.parse_args(["--output", "report.json", "--preset", "medium"])

    def test_selected_qps_deduplicates_requested_order(self):
        self.assertEqual(quality.selected_qps([41, 38, 41, 40, 38]), (41, 38, 40))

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

    def test_historic_jpeg_near_quality_match_is_independent_of_payload_ratio(self):
        comparison = quality.historic_jpeg_q75_comparison(
            quality.HISTORIC_JPEG_Q75["rgb_psnr_db"] + 0.49,
            quality.HISTORIC_JPEG_Q75["payload_bytes"] * 2,
        )
        self.assertTrue(comparison["quality_match_within_db"])
        self.assertEqual(comparison["payload_ratio_to_jpeg"], 2)
        self.assertFalse(comparison["equal_within_tolerance"])

    def test_compare_qp_uses_verified_rgb_constant_qp_options(self):
        commands = []

        def fake_run(command, timeout=quality.PROCESS_TIMEOUT):
            commands.append(command)
            Path(command[-1]).write_bytes(b"data")
            return "", 0.25

        with TemporaryDirectory() as temporary:
            directory = Path(temporary)
            source = directory / "source.rgb"
            source.write_bytes(b"source")
            with patch.object(quality, "run", fake_run), \
                 patch.object(quality, "profile_and_packets", return_value=({}, [4])), \
                 patch.object(quality, "decode_and_measure", return_value=(0.5, {
                     "rgb_psnr_db": 30, "rgb_mae": 1,
                 }, [])):
                result = quality.compare_qp(
                    "ffmpeg", "ffprobe", source, directory, 40, "fast", False,
                )

        self.assertEqual(result["status"], "ok")
        self.assertEqual(result["options"], [
            "-c:v", "libx264rgb", "-preset", "fast", "-tune", "zerolatency",
            "-qp", "40", "-g", "60", "-keyint_min", "60", "-bf", "0",
            "-profile:v", "high444", "-x264-params", "scenecut=0:open-gop=0",
        ])
        option_start = commands[0].index("-c:v")
        actual_options = commands[0][option_start:option_start + len(result["options"])]
        self.assertEqual(actual_options, result["options"])
        self.assertEqual(commands[0][commands[0].index("-pixel_format") + 1], "rgb24")
        self.assertEqual(commands[0][commands[0].index("-f") + 1], "rawvideo")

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
