import importlib.util
import math
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch


SPEC = importlib.util.spec_from_file_location(
    "temporal_nonrepeating_compare", Path(__file__).with_name("temporal_nonrepeating_compare.py"),
)
comparison = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(comparison)


class TemporalNonrepeatingCompareTests(unittest.TestCase):
    def test_cli_defaults_and_bounded_choices(self):
        parser = comparison.build_parser()
        args = parser.parse_args(["--output", "report.json"])
        self.assertEqual(args.frames, 120)
        self.assertIsNone(args.qp)
        self.assertEqual(comparison.FRAME_CHOICES, (60, 120, 300, 1200))
        self.assertEqual(comparison.QPS, (28, 32, 36))
        with self.assertRaises(SystemExit):
            parser.parse_args(["--output", "report.json", "--frames", "61"])
        with self.assertRaises(SystemExit):
            parser.parse_args(["--output", "report.json", "--qp", "30"])

    def test_small_fixture_is_deterministic_and_every_digest_is_distinct(self):
        with TemporaryDirectory() as temporary:
            first, second = Path(temporary) / "first.rgb", Path(temporary) / "second.rgb"
            first_hashes = comparison.write_fixture(first, 8, width=32, height=20)
            second_hashes = comparison.write_fixture(second, 8, width=32, height=20)
            self.assertEqual(first.read_bytes(), second.read_bytes())
        self.assertEqual(first_hashes, second_hashes)
        self.assertEqual(len(first_hashes), len(set(first_hashes)))

    def test_numpy_and_standard_library_generation_match(self):
        expected = comparison.generated_frame(7, width=32, height=20)
        with patch.object(comparison, "np", None):
            self.assertEqual(comparison.generated_frame(7, width=32, height=20), expected)

    def test_metric_reports_exact_and_lossy_values(self):
        state = comparison.metric_state()
        comparison.observe_rgb(state, bytes((0, 10, 20)), bytes((3, 10, 16)))
        metrics = comparison.complete_metrics(state)
        self.assertEqual(metrics["rgb_mae"], 7 / 3)
        self.assertTrue(math.isfinite(metrics["rgb_psnr_db"]))
        exact = comparison.metric_state()
        comparison.observe_rgb(exact, b"\x01\x02\x03", b"\x01\x02\x03")
        self.assertEqual(comparison.complete_metrics(exact), {"rgb_psnr_db": "inf", "rgb_mae": 0})

    def test_hevc_options_are_strict_rgb_rext_constant_qp(self):
        options = comparison.hevc_options(32)
        self.assertIn("constqp", options)
        self.assertEqual(options[options.index("-profile:v") + 1], "rext")
        self.assertEqual(options[options.index("-pix_fmt") + 1], "gbrp")
        self.assertEqual(options[options.index("-color_range") + 1], "pc")
        self.assertEqual(options[options.index("-g") + 1], "60")
        self.assertEqual(options[options.index("-bf") + 1], "0")

    def test_compare_hevc_reports_verified_payload_and_metrics(self):
        with TemporaryDirectory() as temporary:
            directory = Path(temporary)
            source, encoded, decoded = directory / "source.rgb", directory / "hevc-rgb-qp28.h265", directory / "hevc-rgb-qp28.rgb"
            source.write_bytes(b"source")
            encoded.write_bytes(b"encoded")
            decoded.write_bytes(b"decoded")
            with patch.object(comparison, "concurrent_pipe", return_value={"encode_wall_ms": 1, "decode_wall_ms": 2, "concurrent_pipeline_wall_ms": 3}), \
                 patch.object(comparison, "probe_hevc", return_value=({"profile": "Rext"}, [7])), \
                 patch.object(comparison, "measured_frames", return_value={"aggregate": {"rgb_mae": 1}}):
                result = comparison.compare_hevc("ffmpeg", "ffprobe", source, directory, 1, ["a"], 28)
        self.assertEqual(result["status"], "ok")
        self.assertEqual(result["payload_bytes"], 7)
        self.assertEqual(result["per_frame_payload_bytes"], [7])
        self.assertEqual(result["metrics"]["aggregate"]["rgb_mae"], 1)


if __name__ == "__main__":
    unittest.main()
