import io
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import temporal_gbr_pipeline as pipeline


class PipelineTests(unittest.TestCase):
    def test_exact_plane_order_and_extent(self):
        if pipeline.fixture.np is None:
            self.skipTest("NumPy is optional outside the workstation benchmark")
        packed = bytearray(9)
        pipeline.pack_gbr(bytes((1,2,3,4,5,6,7,8,9)), packed, 3)
        self.assertEqual(packed, bytes((7,1,4,8,2,5,9,3,6)))
        for raw, size in [(b"", 3), (bytes(8), 3), (bytes(9), 4)]:
            sentinel = bytearray(b"!" * 9)
            with self.assertRaises(ValueError):
                pipeline.pack_gbr(raw, sentinel, size)
            self.assertEqual(sentinel, b"!" * 9)

    def test_frame_extent_and_partial_eof(self):
        raw = bytearray(6)
        stream = io.BytesIO(b"abcdef")
        self.assertTrue(pipeline.read_frame(stream, raw))
        self.assertEqual(raw, b"abcdef")
        self.assertFalse(pipeline.read_frame(stream, raw))
        with self.assertRaises(ValueError):
            pipeline.read_frame(io.BytesIO(b"abc"), raw)

    def test_cadence_includes_startup_and_excludes_partial_final_second(self):
        self.assertEqual(pipeline.cadence([1.2,1.8,2.1,3.2], 3.5), [0,2,1])
        self.assertEqual(pipeline.percentile([1,4,3,2], 95), 4)
        self.assertEqual(pipeline.percentile([1,4,3,2], 50), 2)

    def test_available_relay_preserves_exact_bytes_and_bounds_chunks(self):
        data = bytes(range(256)) * 1000
        for mode, bound in (("buffered", 1024*1024), ("available", 64*1024)):
            chunks = list(pipeline.relay_chunks(io.BytesIO(data), mode))
            self.assertEqual(b"".join(chunks), data)
            self.assertTrue(all(0 < len(c) <= bound for c in chunks))
        with self.assertRaises(ValueError):
            list(pipeline.relay_chunks(io.BytesIO(data), "invalid"))

    def test_invalid_sink_rejected_before_starting_any_process(self):
        with self.assertRaises(ValueError):
            pipeline.run_pipeline("never-execute", None, None, None, 120, 28,
                                  "cpu", "available", "unknown")

    def test_explicit_decoders_no_automatic_color_conversion(self):
        for name, fmt in (("cpu", "gbrp"), ("cuvid", "yuv444p")):
            args = pipeline.decoder_command("ffmpeg", name, "pipe:0")
            self.assertIn("-noauto_conversion_filters", args)
            self.assertEqual(args[args.index("-pix_fmt") + 1], fmt)
            self.assertEqual(args[args.index("-c:v") + 1], pipeline.DECODERS[name][0])


if __name__ == "__main__":
    unittest.main()
