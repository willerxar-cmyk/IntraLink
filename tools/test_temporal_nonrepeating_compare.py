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

    def test_ui_workload_is_distinct_and_original_default_is_unchanged(self):
        self.assertEqual(comparison.workload_frame(7, 32, 20, "dense"), comparison.generated_frame(7, 32, 20))
        self.assertEqual(len({comparison.ui_frame(i, 32, 20) for i in range(120)}), 120)
        self.assertEqual(comparison.workload_frame(0, 32, 20, "mixed"), comparison.ui_frame(0, 32, 20))
        self.assertEqual(comparison.workload_frame(60, 32, 20, "mixed"), comparison.generated_frame(60, 32, 20))

    def test_single_probe_requires_exact_counts_gop_and_payload(self):
        with TemporaryDirectory() as temporary:
            path = Path(temporary) / "fixture.hevc"
            path.write_bytes(b"1234567")
            stream = {"codec_name":"hevc","profile":"Rext","width":1920,"height":1080,"pix_fmt":"gbrp",
                      "color_space":"gbr","color_range":"pc","nb_read_frames":"2","nb_read_packets":"2"}
            entries = [{"type":"packet","size":"3"},{"type":"frame","pict_type":"I"},
                       {"type":"packet","size":"4"},{"type":"frame","pict_type":"P"}]
            with patch.object(comparison, "ffprobe_json", return_value={"streams":[stream],"packets_and_frames":entries}) as probe:
                self.assertEqual(comparison.probe_hevc("ffprobe", path, 2), (stream, [3,4]))
                self.assertEqual(probe.call_count, 1)
                entries[3]["pict_type"] = "B"
                with self.assertRaises(ValueError):
                    comparison.probe_hevc("ffprobe", path, 2)
                entries[3]["pict_type"] = "P"
                entries[2]["size"] = "5"
                with self.assertRaises(ValueError):
                    comparison.probe_hevc("ffprobe", path, 2)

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
